# Archive inputs

VibeLint 0.5.0 can analyze a supported archive directly without manual extraction. The same archive pipeline is used by the CLI (`vibelint scan ARCHIVE`), the MCP tools `vibelint_scan`, `vibelint_compare` and `vibelint_readiness`, and the desktop **Open Archive** / drag-and-drop workflow. JSON, SARIF, text, Markdown, HTML and the desktop dashboard all receive the same report, with paths relative to the project root inside the archive.

`vibelint compare BASE CURRENT` also accepts folders, archives or one of each. Both snapshots are extracted into separate private workspaces with the same signature checks, budgets and cleanup, and reports contain only snapshot-relative paths and comparison labels. `vibelint readiness ARCHIVE` uses the same safe workspace extraction before checking files and cleans up before exit.

## Supported formats

Formats are detected by file signature, not by extension. A ZIP renamed to `.bin` is accepted; a text file named `.zip` is rejected.

| Format | Detection | Extraction |
| --- | --- | --- |
| ZIP, ZIP64 | `PK\x03\x04`, `PK\x05\x06`, `PK\x07\x08` | Streaming, first occurrence wins for duplicate names |
| TAR | POSIX/ustar header or checksum | Streaming |
| TAR.GZ, TGZ | gzip stream whose decoded content is TAR | Streaming |
| TAR.XZ | xz stream whose decoded content is TAR | Streaming |
| TAR.BZ2 | bzip2 stream whose decoded content is TAR | Streaming |
| TAR.ZST | zstd stream whose decoded content is TAR | Streaming |
| GZIP single file | gzip stream that is not TAR | Streaming, output name derived from the archive name |
| 7Z | `7z\xBC\xAF\x27\x1C` | Streaming via `sevenz-rust2` with memory limits |
| RAR | `Rar!\x1A\x07` | Detected and rejected with an explicit `unsupported` error |

Standalone `.bz2`, `.xz` and `.zst` streams (not TAR archives) are rejected as invalid. RAR is never extracted.

## Safety model

Archives are untrusted input. Extraction happens in a private, randomly named temporary workspace owned by `ArchiveWorkspace`. Dropping the workspace deletes it, and every success, error and cancellation path also performs explicit cleanup before completion. Temporary paths never appear in reports, diagnostics or desktop progress events.

Every entry passes through these checks before any filesystem write:

- **Path normalization:** backslashes are treated as separators; absolute paths, drive prefixes, UNC paths, `..` traversal, empty segments, control characters, colons (drive/alternate streams), trailing dots or spaces, Windows reserved device names (`CON`, `PRN`, `AUX`, `NUL`, `COM1`-`COM9`, `LPT1`-`LPT9`, `CLOCK$`, ...) and over-long components or paths are rejected. Paths longer than 260 characters are extracted under an extended-length Windows path.
- **Entry types:** symlinks, hard links, FIFOs, character/block devices and other non-regular entries are skipped and reported in `coverage.unsupported` with the original archive path. They are never materialized.
- **Encryption:** ZIP entries with the encryption flag, encrypted 7z archives and password-required archives are rejected with an `encrypted` error. Passwords are not supported.
- **Duplicates:** the first occurrence of a path is kept; later duplicates are skipped and recorded as diagnostics. For ZIP archives the raw central directory is filtered before the ZIP reader (which would otherwise let a later duplicate replace an earlier entry), so first-wins is guaranteed even for duplicate names that the writer library would collapse.
- **Budgets are enforced on real streamed bytes, not headers:**
  - maximum entry count (default 100,000),
  - maximum total extracted bytes (default 1 GiB),
  - maximum bytes per entry (default 256 MiB),
  - maximum expansion ratio (default 512, checked against actual written bytes and compressed entry size),
  - maximum nesting depth (default 1; `0` detects nested archives without extracting them),
  - maximum path length (default 1,024 characters),
  - decoder memory limit for 7z (default 256 MiB).
- **Collision handling:** files are created with `create_new`; an entry that would overwrite an existing file or collide with a directory is skipped or rejected, never written through.
- **Corruption:** truncated archives, entries larger or smaller than declared, checksum failures and stream budget overruns stop extraction with explicit `corrupted`, `invalid` or `limit` errors.

## Limits are operator-controlled

Project configuration (`vibelint.toml`) is untrusted when it comes from an archive. It cannot relax archive limits; unknown keys are rejected by the configuration parser, and archive limits are read only from CLI flags or environment variables.

CLI flags (scan):

```text
--archive-max-depth N       nested extraction depth, 0-8 (default 1)
--archive-max-mb MB         total extracted MiB, 1-65536 (default 1024)
--archive-max-file-mb MB    per-entry MiB, 1-16384 (default 256)
--archive-max-files N       entry count, 1-10000000 (default 100000)
--archive-max-ratio RATIO   expansion ratio, 1-100000 (default 512)
```

Environment variables (CLI, MCP server, desktop):

- `VIBELINT_ARCHIVE_MAX_FILES`
- `VIBELINT_ARCHIVE_MAX_BYTES`
- `VIBELINT_ARCHIVE_MAX_FILE_BYTES`
- `VIBELINT_ARCHIVE_MAX_RATIO`
- `VIBELINT_ARCHIVE_MAX_DEPTH`
- `VIBELINT_ARCHIVE_MAX_PATH_CHARS`
- `VIBELINT_ARCHIVE_MAX_MEMORY_MB`
- `VIBELINT_ARCHIVE_TEMP_DIR` (put the private workspace under a chosen directory)

## Root unwrapping and paths

If every extracted entry lives under one top-level directory (ignoring `__MACOSX` and `.DS_Store`), that directory becomes the scan root so that findings and configuration resolve as if the project folder had been selected directly. Paths in findings, coverage, diagnostics and reports are relative to that root and preserve the original archive entry names, including Unicode, Persian and long paths. For archives with multiple top-level roots, the extraction root itself is scanned as a multi-project workspace.

A single top-level root is only unwrapped after extraction; preview metadata from `inspect` reports the archive's literal project roots as estimates. That is expected.

## Nested archives

Nested archives are detected by signature while streaming each file. With the default depth of 1, a nested archive is kept and extracted into a sibling `<name>.extracted/` directory under the same byte, entry and ratio budgets, and a warning is recorded. At the depth limit, the nested archive is kept as a file and a warning is emitted; its contents are not analyzed. A failed nested extraction is reported as a skipped nested entry without aborting the outer scan.

## Errors

| Condition | CLI exit | MCP error code | Desktop error code |
| --- | --- | --- | --- |
| Invalid signature / malformed archive | 2 | `invalid-archive` | `archive-invalid` |
| Truncated or corrupted archive | 2 | `corrupted-archive` | `archive-corrupted` |
| Password protected | 2 | `encrypted-archive` | `archive-encrypted` |
| RAR or unsupported method | 2 | `unsupported-archive` | `archive-unsupported` |
| Budget exceeded | 2 | `archive-limit` | `archive-limit` |
| Unsafe path/entry collision | 2 | `unsafe-archive` | `archive-unsafe` |
| Empty archive | 2 | `empty-archive` | `archive-empty` or `empty` when no supported source exists |
| I/O or temporary directory failure | 2 | `archive-io` | `archive-io` |

Nested archive extraction of a corrupted inner archive is degraded to a skipped entry with diagnostics; the outer archive can still produce a report.

## CLI examples

```sh
vibelint scan project.zip --format html -o report.html
vibelint scan release.tar.zst --format json --archive-max-files 200000
vibelint scan bundle.7z --archive-max-mb 2048 --archive-max-ratio 1024
vibelint scan nested.zip --archive-max-depth 2
```

`vibelint diff ARCHIVE` is rejected with a clear message: archives do not contain Git history. Extract the archive and run `diff` inside a Git worktree when history is needed.

MCP scans accept archive paths relative to the fixed root (`{"path": "bundle.zip"}`), keep the same cache/content-stamp semantics, and return `archive-no-git` for `vibelint_diff` on an archive.

## Desktop

The desktop launcher exposes **Open Folder**, **Open Archive** and **Drag & Drop**. The native archive picker filters ZIP, 7z, RAR, TAR, TGZ, GZ, XZ, BZ2 and ZST files and keeps an **All Files** fallback; extraction still validates the actual signature. Before analysis the desktop shows metadata from signature inspection (format, archive size, estimated extracted size, entry counts, languages, project roots, skipped entries and bounded warnings). Progress events report phases (`validating`, `reading`, `discovering`, `preparing`, `indexing`, `analyzing`, `generating`, `cleaning`, `completed`), and **Cancel** sets the shared cancellation token checked by extraction, hashing, batch discovery/parsing and before report write. Cancelled or failed scans leave the previous `latest.html` unchanged.
