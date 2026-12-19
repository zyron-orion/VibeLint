# VibeLint 0.2.0 candidate verification

The review started from the supplied development archive. The original Linux run passed 148 tests and failed two Python cases. Added regressions for import-only Java cycles, cache invalidation on newly oversized files, and cancellation state cleanup.

## Reproduce locally

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --release --locked
target/release/vibelint scan tests/fixtures/polyglot --format compact
target/release/vibelint scan . --format json
python scripts/check_mcp.py target/release/vibelint
```

The Linux suite passed 153 tests. Formatting and strict Clippy passed. Cargo checked the tests for x86_64-pc-windows-gnu and x86_64-apple-darwin using the portable blake3/pure feature and Zig as C compiler. These checks do not execute native applications. For native Windows, Linux and macOS results, see the CI run linked in the GitHub release notes.

The HTML checks loaded the generated documents into an offline Chromium page. Both scan and diff rendered at widths of 390, 768 and 1440 pixels without page-level horizontal overflow. Search, reset and chart filters worked. Direct file URL navigation was blocked by the review browser policy. See docs/examples for the standalone files.

The independent Python MCP SDK 1.29.0 drove all four tools against a disposable Git repository. Client-specific setup and remaining limitations are documented in docs/mcp/README.md.

The self-scan uses max_complexity 10. The src directory still contains complex parser, resolution, rule and protocol functions. These are maintainability signals and have not been suppressed. The benchmark fixtures deliberately contain clones, dead code and branch-heavy functions. See docs/accuracy.md for the revised evaluation and raw evidence.

The optimized Linux build passed the independent MCP workflow. The final scan report matched the sample HTML byte for byte. The source tree has 34 complexity warnings in src and no other findings in src. Run `python scripts/check_html.py` with Playwright and Chromium installed to check the generated examples. Set CHROMIUM to an existing Chromium executable if needed.
