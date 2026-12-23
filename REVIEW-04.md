# VibeLint 0.4.0 — Linux follow-up

This is a source candidate. Earlier reports and performance numbers describe the incoming snapshot. No deployment or release was made.

## Changes

- Added Tree-sitter analysis of named C, C++, C#, PHP and Ruby definitions with bodies. CPLX001 counts branches and DUP001 compares token sequences within one language family and project. The new adapters retain identifier spelling. They do not provide dead code or dependency inference.
- Excluded inventory-only languages from analyzed counts and project coverage. Their paths and reasons remain in the report. Structural checks and evidence files still have their own coverage notes.
- CLI and desktop reuse per-file parser facts on report cache misses. This still requires reading inputs and rebuilding global graphs and findings. The cache is bounded by fixed slots. A collision, corrupt entry, or large record triggers reparsing. Local caches can contain identifiers and literals. See SECURITY_REVIEW.md.
- The desktop archive picker no longer advertises RAR. A bilingual selector controls preview and extraction limits. Environment overrides still apply. The scan controls remain visible at small window sizes.
- Restored binary/text checksum handling in the draft-upload workflow. Local checks accepted both markers and rejected an incorrect filename.

## Checks

- Linux debug CLI and Tauri builds. Rust workspace tests, desktop crate test, formatting and workspace Clippy. Gateway tests used local fixtures.
- On Linux the native picker displayed ZIP files. A Persian filename worked. The generated Persian dashboard opened in WebKit. The larger limit preset refreshed the preview.
- A 10,000-file Python ZIP completed in the CLI. A multilingual fixture produced 10 complexity findings and 5 duplicate groups. Results agreed across folder and archive scans, and across cached and uncached scans after an edit.
- The eight original labeled comparisons matched the stored baseline. They do not establish precision or recall for new languages.
- Desktop Playwright checks passed. 164 web checks ran over HTTP. Chromium policy prevented eight file-URL checks. The original test suite still includes them.
- Windows and macOS builds, release packaging, production AI requests, external analyzer comparisons and 100k-file performance remain unverified in this review.
