# VibeLint 0.4.0 Performance Report

Date: 2026-12-21 (completion-pass update: 2026-12-22)

This report records only measurements that were actually executed with the release binaries in this work environment. Raw machine-readable results are in `bench/results-v0.4.0.json`, `bench/results-v0.4.0-cache.json`, `bench/results-v0.4.0-100k-supplement.json` (snapshot 0.4.0 binary) and `bench/results-v0.4.0-final-sanity.json` (final 0.4.0 binary); the harness is `scripts/bench_v04.py`.

## 1. Environment and method

- Host: AMD Ryzen 7 7730U, 8 cores / 16 logical processors, 10,077 MiB RAM, Windows 11 Pro build 26300 (x64), shared interactive desktop with other applications running.
- Toolchain: `rustc 1.100.1`, host `x86_64-pc-windows-gnu` (MinGW-w64 UCRT, GCC 16.2.0). Release binaries built with `--locked`.
- Baseline binary: `D:\vibelint-target\release\vibelint.exe` (`vibelint 0.3.0`, 16,339,456 bytes).
- New binary used for the snapshot table in sections 2 to 5: `D:\vibelint-tmp\v04-release-target\release\vibelint.exe` (`vibelint 0.4.0`, 18,300,928 bytes; the 0.4.0 snapshot built before the completion pass, so its timings do not include the seven added tree-sitter grammars, scope/compare/framework code, chat assets or per-file syntax cache). The final packaged release binary built from the final source is 48,297,472 bytes (SHA-256 `1a387a44713493cf8a0c8280d6e46864339d2bc128a9293c2a9a08f4d385df8b`); its sanity measurements are in section 6.
- Fixture: deterministic TypeScript repository generated on `D:\vibelint-tmp\bench-v04` with `src/main.ts`, `package.json`, `vibelint.toml`, and `files` modules connected as import chains of at most 50 files under `main.ts` bucket roots. Findings are injected every 100 files. A linear 10,000-deep import chain crashed the 0.3.0 baseline with a stack overflow (`0xc00000fd`), so the bucketed fixture is used for all sizes.
- Scan command for 0.3.0: `vibelint scan <repo> --format json --threads 4`. For 0.4.0: the same plus `--memory-mb 64`. `VIBELINT_NO_CACHE=1` was set for scan measurements.
- Each reported sample excludes one warm-up run (except the single-run cold cache measurement and 100k runs, see below). Wall time is measured in Python with `time.perf_counter()`. Peak working set comes from `psutil` `peak_wset`, polled while the child runs; stdout and stderr go to temporary files to avoid pipe deadlocks.
- Warm-up and measured outputs are parsed as JSON and findings/analyzed counts are compared.

## 2. Large repository scans (4 threads, 64 MiB streaming batch budget for 0.4.0)

| Files | Runs | 0.3.0 median (s) | 0.4.0 median (s) | 0.3.0 peak MB | 0.4.0 peak MB | 0.3.0 / 0.4.0 time | Findings old / new | Analyzed old / new | 0.4.0 batches | 0.4.0 max batch bytes |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 1,000 | 3 | 0.3081 | 0.3479 | 18.9 | 20.7 | 0.89 | 45 / 45 | 1,001 / 1,001 | 4 | 48,501 |
| 10,000 | 3 | 2.9247 | 3.3630 | 70.1 | 77.3 | 0.87 | 135 / 135 | 10,001 / 10,001 | 40 | 49,769 |
| 50,000 | 2 | 17.3940 | 19.3210 | 287.6 | 313.7 | 0.90 | 535 / 535 | 50,001 / 50,001 | 196 | 80,990 |
| 100,000 | 1 | not included (see below) | 241.3156 | n/a | 614.9 | n/a | n/a / 1,035 | n/a / 100,001 | 391 | 163,326 |

Interpretation, stated plainly:

- On 1,000 to 50,000 files, 0.4.0 is about 10% to 13% slower than 0.3.0 in wall time and uses about 8% to 10% more peak memory. The new scan path adds streaming plan metadata, source classification, project detection and the richer report fields. No speedup over 0.3.0 is claimed for uncached scans. Finding counts and analyzed file counts are identical at every size where the baseline completed.
- The fixed 256-file batch cap binds before the 64 MiB budget for these small files: 100,001 candidates produce 391 batches, and `max_batch_bytes` is 163,326 bytes, far below the 64 MiB budget. The 50,000-file scan similarly used 196 batches and a maximum batch of 80,990 bytes.
- The single 100,000-file harness measurement took 241.3 seconds. This shared environment showed occasional multi-minute I/O stalls on first access to large newly generated trees (the same stall affected the 0.3.0 baseline and the first cold-cache measurement). A follow-up run of the same 0.4.0 binary and command immediately after the harness completed took **53.611 seconds** with the same peak of 614.9 MB, 391 batches, 1,035 findings and 100,001 analyzed files (`bench/results-v0.4.0-100k-supplement.json`). Both values are reported rather than selecting only the faster one.
- A 0.3.0 run on the 100,000-file fixture was started twice in the final harness run and stalled at low CPU for more than 14 minutes, so the 100,000-file baseline row is omitted from the final JSON (`--old-max 50000`) instead of presenting a misleading baseline number. An earlier incomplete harness attempt had recorded roughly 28.9 s for 0.3.0 and 32.8 s for 0.4.0 at 100k before failing later in the harness; the wide run-to-run variance on this host means single-run 100k timings should be treated as indicative only.
- Peak memory grows with repository size (20.7 MB at 1k, 77.3 MB at 10k, 313.7 MB at 50k, 614.9 MB at 100k). `--memory-mb 64` bounds the raw bytes admitted per streaming batch; it does **not** cap the compact parsed facts, reports, or Rust lexer source retained for later macro rules. The README and release notes disclose this limitation. A claim that the whole scan is capped at 64 MB would be false.

## 3. Direct ZIP archive scan

A 1,000-file fixture (same contents as `repo-1000`) was packed with Python `zipfile` into a 244,577-byte ZIP under a single top-level `Project/` directory and scanned directly by 0.4.0.

| Metric | 0.3.0 | 0.4.0 |
| --- | --- | --- |
| Exit code | 2 (`path ... is not a directory`) | 0 |
| Median wall time (3 runs) | n/a | 0.9531 s |
| Peak working set | n/a | 21.3 MB |
| Findings | n/a | 45 |
| Analyzed files | n/a | 1,001 |

The 0.4.0 archive scan includes signature detection, secure extraction into the private temporary workspace, streaming analysis, cleanup and JSON output. It is about 0.6 s slower than the equivalent folder scan for this small fixture, which is the extraction and archive validation cost.

## 4. Persistent content-addressed cache (10,000 files)

The cache stores the whole report under a key computed from tool/schema versions, settings, category filter, memory budget, root name, discovery metadata and the content hash of every candidate file. Unchanged runs still walk the tree and re-hash contents; metadata timestamps are not trusted, so a content change always invalidates even if mtime is preserved.

Primary harness entry (`bench/results-v0.4.0.json`):

| Measurement | Time | Peak MB | Notes |
| --- | --- | --- | --- |
| "Cold" first run, fresh cache dir, single run, no warm-up | 26.8415 s | 77.8 | Outlier: the single cold run hit the same environment I/O stall described above. |
| Cache hit, median of 3 | 3.2882 s | 23.8 | Findings identical to cold run. |
| One changed file (new function added), single run | 5.2618 s | 77.1 | New findings count 136 vs 135; new cache entry stored. |

Because the single cold sample was dominated by an environment stall, the cold/hit comparison was repeated immediately after the harness with three fresh cache directories and the same binary/command (`bench/results-v0.4.0-cache.json`):

| Measurement | Runs | Median time | Median peak MB |
| --- | --- | --- | --- |
| Cold scan with empty cache directory | 3 | 4.9306 s (4.8850, 4.9306, 5.0181) | 78.1 |
| Warm cache hit | 3 | 3.1458 s (3.1572, 3.0630, 3.1458) | 23.9 |

Uncached 0.4.0 scan of the same fixture was 3.3630 s at 77.3 MB peak. Therefore, on this small-file workload a warm cache hit is only about 6% to 7% faster in wall time than an uncached scan, because discovery and content hashing still run; it cuts peak memory by about 69% and skips parsing/rules. The cache is a correctness-first persistent result cache, not a dramatic speedup claim.

Correctness observations from the same runs: cache hit output is byte-identical to the cold report; changing one file produced a new finding and a second cache entry; restoring/altering files changes the content-hash key; `--no-cache` never reads or writes the store. Cache entries were 2 after the content-change check. Bounds and validation are covered by `src/cache.rs` tests and `tests/languages_monorepo.rs`.

## 5. HTML report generation

Fixture: 5,001 TypeScript files, 5,000 orphan modules, 5,000 findings, health 79 (scored). Three runs per binary after one warm-up, output written inside the fixture directory (0.3.0 rejects output paths outside the scanned directory).

| Version | Median wall time | Min / max | HTML bytes |
| --- | --- | --- | --- |
| 0.3.0 | 1.6123 s | 1.5807 / 1.6459 | 4,852,260 |
| 0.4.0 | 1.8074 s | 1.7783 / 1.8102 | 4,917,585 |

0.4.0 is about 12% slower and 1.3% larger for this 5,000-finding report, consistent with the added projects/coverage/generated/scan-stat payload and dashboard controls. The dashboard still embeds the report JSON; bounded DOM rendering does not remove initial JSON parse cost.

## 6. Binary size and verification

- Release CLI binary: 16,339,456 bytes (0.3.0) to 18,300,928 bytes (0.4.0 snapshot) to 48,297,472 bytes (final 0.4.0), about 2.96x the 0.3.0 size. The jump from the snapshot to the final binary (+163.9%) comes from the seven added tree-sitter grammar adapters (Kotlin, Swift, Dart, Lua, Scala, Shell, PowerShell) and completion-pass code/assets; `objdump -h` shows no debug sections in the final binary.
- `scripts/bench_v04.py` was run with `--sizes 1000,10000,50000,100000 --old-max 50000 --threads 4` and exited 0 after writing `bench/results-v0.4.0.json`. Those measurements used the 18,300,928-byte 0.4.0 snapshot binary, not the final 48,297,472-byte binary.

### Final-binary sanity check (2026-12-22)

`scripts/bench_v04.py` was rerun with the final 48,297,472-byte binary and `--sizes 1000,10000 --threads 4`, writing `bench/results-v0.4.0-final-sanity.json`. The run covered 1,000 and 10,000 file scans (3 measured runs after warm-up), the 1,000-file ZIP, the 10,000-file cache flow and 5,000-finding HTML generation. The 50,000 and 100,000 file sizes were not rerun with the final binary.

| Measurement | 0.3.0 | 0.4.0 final | Peak MB (old / final) |
| --- | --- | --- | --- |
| Scan 1,000 files median | 0.3253 s | 0.3686 s | 19.1 / 21.3 |
| Scan 10,000 files median | 2.9776 s | 3.3872 s | 70.8 / 76.7 |
| ZIP 1,000 files median | exit 2 (unsupported) | 1.0682 s, 45 findings, 1,001 analyzed | n/a / 21.5 |
| Cache hit 10,000 files median | n/a | 3.0470 s, findings identical to cold | n/a / 18.8 |
| Cache cold 10,000 files (single run) | n/a | 14.8649 s (host I/O outlier, same pattern as section 4) | n/a / 80.1 |
| Cache changed-file 10,000 files (single run) | n/a | 10.4834 s, 136 vs 135 findings, 2 entries | n/a / 80.2 |
| 5,000-finding HTML median | 1.5964 s, 4,852,260 bytes | 1.7915 s, 5,056,969 bytes | n/a |

The final binary shows the same pattern as the snapshot: uncached scans are about 12% to 14% slower than 0.3.0 on these small/medium fixtures and use slightly more peak memory, while a warm cache hit is about 10% faster than the uncached 0.4.0 final scan (3.047 s vs 3.387 s) and cuts peak memory by about 75% (18.8 MB vs 76.7 MB). The single cold-cache and changed-file runs again showed host I/O stalls and are single runs, so they are not stable medians. HTML size grew to 5,056,969 bytes (+4.2% over 0.3.0) with the added chat workspace and panels.

## 7. Residual performance limits

- `diff` mode still builds an eager base snapshot; bounded streaming applies to `scan` (folder and archive) across CLI, MCP and desktop.
- Parsed facts and report data remain proportional to repository size; the 64 MiB default batch budget is not a total process memory limit.
- Cache hits re-read and hash all candidate contents for safety; they save parse/rule work and memory, not discovery I/O.
- Measurements come from one shared Windows host. Small-size medians were stable, while 100k and first-cold-run samples showed large environment-induced variance; no cross-platform 0.4.0 benchmark was run in this environment.
- The full 50k/100k table was measured with the 0.4.0 snapshot binary; the final binary was only re-checked at 1k/10k plus ZIP, cache and HTML. The final binary's larger size and additional language grammars may affect launch time and live memory, which this sanity run did not isolate.
