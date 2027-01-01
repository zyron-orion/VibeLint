# VibeLint Desktop 0.5.0

The desktop launcher runs the same Rust engine and streaming pipeline as `vibelint scan`, with the same project settings, ignore rules, archive security, coverage reporting and offline HTML dashboard. Git comparisons, snapshot comparison without Git, release readiness, SARIF output, project bootstrap, MCP, automation and extra export formats remain available from the CLI.

## What is new in 0.5.0

Choose **Pre-share check**, select a folder or drop a supported archive, then click **Check before sharing**. The local check groups findings by what to clean, exclude from the shared copy or review. It changes no files, uploads nothing and adds no history entry. Green means nothing suspicious was found within the scan limits. It is not a security guarantee.

برای **بررسی قبل از ارسال**، این گزینه را بالای پنجره انتخاب کنید، پوشه یا آرشیو را روی برنامه بکشید و **شروع بررسی** را بزنید. نتیجه در برنامه نمایش داده می‌شود. این بررسی فایل‌ها را تغییر نمی‌دهد و چیزی در سابقه ذخیره یا به اینترنت ارسال نمی‌کند. وضعیت سبز یعنی در محدودهٔ بررسی مورد مشکوکی پیدا نشده و تضمین امنیت نیست.

The existing code review flow and CSP are preserved. The bundled engine includes the readiness scanner fix (no duplicate secret findings on very long lines and content-based binary detection), so CLI and desktop scans use the same corrected code. SARIF output, time-boxed readiness exceptions and `vibelint init` are CLI and MCP features; see the [0.5.0 release notes](release-v0.5.0.md).

## Desktop features introduced in 0.4.0

- Enable **Compare with a previous version**, then choose a previous folder or archive. The main input represents the current version. History is opt-in and you can clear previously saved paths and scores from Recent analyses.
- برای مقایسه، ابتدا نسخهٔ فعلی را انتخاب کنید. گزینهٔ «مقایسه با نسخهٔ قبلی» را بزنید و پوشه یا آرشیو قدیمی را مشخص کنید. ثبت مسیرها پیش‌فرض خاموش است. «پاک کردن سابقه» فایل گزارش را حذف نمی‌کند.

- **Open Folder**, **Open Archive** and **Drag & Drop** are three explicit options on the start screen. Persian labels: **انتخاب پوشه**، **انتخاب فایل فشرده**، **کشیدن و رها کردن**.
- **Open Archive** uses the native `rfd` file picker with archive filters (ZIP, 7z, TAR, TGZ, GZ, XZ, BZ2, ZST) plus an **All Files** fallback. The backend always validates the real signature; RAR is detected and rejected with a clear explanation.
- **Scan controls**: smart (default, recommended), full or custom mode with comma-separated include globs, per-batch memory budget (32 to 256 MiB), parser thread count, archive limit profile and a light/dark theme toggle. Preview file counts and analysis use the same selected scope; custom globs are validated by the core settings parser.
- **Recent analyses and health trend**: only scans with **Save path and result on this device** checked append to a bounded local `history.json` (20 entries, atomic write) in the app data directory. The start screen shows recent projects, scores, finding counts and a real SVG health trend from stored scored scans. Clicking a recent item re-inspects its target. History is never uploaded.
- **Preview before analysis**: selecting a folder or archive calls `inspect_target` and shows metadata (kind, format, archive size, estimated extracted size marked with ≈, file and directory counts, languages, project roots, skipped entries, bounded warnings and the selected path). Archive preview never extracts user files into the selected folder.
- **Drag & Drop**: dropping exactly one folder or archive works the same way as the pickers. Multiple dropped paths show a bilingual error; nothing is analyzed.
- **Real progress**: backend progress hooks emit Tauri `scan-progress` events with phases `validating`, `reading`, `discovering`, `preparing`, `indexing`, `analyzing`, `generating`, `cleaning`, `completed`, plus counts, current relative path, elapsed milliseconds, files per second, estimated seconds remaining and messages when available. The UI shows a determinate progress bar when `total` is known, an indeterminate bar otherwise, and throughput/ETA text when measured.
- **Cancel**: the Cancel button calls `cancel_scan`; the shared cancellation token is checked by archive extraction, content hashing, batch discovery/reading/parsing and before report write. Cancelling leaves the previous `latest.html` untouched and removes the private work area.
- **Bilingual errors** for folder, config, save, empty, browser, scan, busy, cancelled, cleanup, multiple, path, and all archive errors (`archive-invalid`, `archive-corrupted`, `archive-encrypted`, `archive-unsupported`, `archive-limit`, `archive-unsafe`, `archive-empty`, `archive-io`).
- **Report parity**: the generated report is the same typed HTML report as the CLI, with `projects`, `generated_summary`, `scan_stats`, `scope`, per-project health, finding snippets and archive diagnostics. It never contains temporary extraction paths. The result card shows the health score when available.

![Desktop launcher with folder, archive and drag-and-drop options](assets/screenshots/desktop-en.png)

## Windows quick start

1. Extract the Windows x64 desktop archive and keep any included DLLs beside `VibeLint.exe`.
2. Open `VibeLint.exe`. The portable build requires the [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/).
3. Choose **Open Folder** or **Open Archive**, or drop one project folder/archive on the window.
4. Check the preview metadata and click **Analyze and build report**. When it completes, the report opens in the default HTML handler. If it does not open, click **Open dashboard**.

## Linux x64

Extract the desktop tarball and launch `vibelint-desktop` / the VibeLint executable. The build requires GTK 3, WebKitGTK 4.1, xdg-open and a desktop file picker (XDG portal or Zenity). Native picker availability depends on the desktop portal installed by the distribution.

## Reports, cache and privacy

- On Windows the latest report is stored at `%LOCALAPPDATA%\ir.zyrondev.vibelint\latest.html`. Successful scans replace it atomically; failed, empty or cancelled scans leave the previous report unchanged. Copy it elsewhere to keep a history.
- Reports can contain project identifiers and code details. Delete the file when no longer needed.
- Archives are extracted to a private temporary workspace under the OS temp directory (override with `VIBELINT_ARCHIVE_TEMP_DIR`) and removed on completion, failure, cancellation or drop. Archive limits come from `VIBELINT_ARCHIVE_*` environment variables, never from `vibelint.toml` inside an archive.
- The desktop uses the same persistent content-addressed cache as the CLI unless `VIBELINT_NO_CACHE=1`/`VIBELINT_CACHE=0`. Set `VIBELINT_CACHE_DIR` to relocate it.
- The launcher never submits code for AI review. The dashboard's optional AI panel is opt-in, previews the exact payload and requires confirmation.

## Tauri commands

| Command | Purpose |
| --- | --- |
| `choose_folder()` | Native folder picker (`pick_folder`). |
| `choose_archive()` | Native file picker (`pick_file`) with archive filters and All Files fallback. |
| `inspect_target(path, profile, mode, include, languages)` | Folder or archive preview metadata using the selected scope; no extraction into user folders. |
| `analyze_target(path, fa, baseline, remember, profile, mode, include, languages, memoryMb, threads)` | Runs the streaming/archive scan with overrides, emits progress events (including ETA/speed), atomically writes `latest.html`, opens it, and records a history entry. Returns stable error codes and optional `health_score`. |
| `cancel_scan()` | Cancels the active job token, if any. |
| `reopen()` | Reopens the last saved report. |
| `clear_history()` | Removes the saved path and score list. It leaves reports intact. |
| `scan_history()` | Returns the bounded local scan history (newest entries last). |

One analysis runs at a time; a second request returns `busy`. The CSP remains local-only (`default-src 'self'; connect-src ipc: http://ipc.localhost; object-src 'none'; base-uri 'none'; form-action 'none'`), all UI strings are rendered with DOM text nodes, and preview metadata is treated as untrusted text.

## Build from source

Install Rust and the [Tauri v2 prerequisites](https://v2.tauri.app/start/prerequisites/) for your system, then run:

```sh
cargo check --locked --manifest-path desktop/Cargo.toml
cargo build --release --locked --manifest-path desktop/Cargo.toml
```

The frontend is static (`desktop/ui/`) with no JavaScript build step. `desktop/Cargo.lock` is separate from the CLI lockfile.

## Tests

- Native scan core (no WebView): `cargo test --test desktop --locked -- --test-threads=1` covers folder/archive parity, preview metadata, RAR/encrypted/unsafe errors, custom temp cleanup, previous-report preservation and cancellation from a real progress event.
- Frontend (mocked Tauri IPC/events, Chromium via Playwright): install dependencies in `scripts/web-tests` and run `CHROME_PATH=/path/to/chrome node scripts/web-tests/desktop.mjs` from that directory. It covers English/Persian labels, pickers, preview, progress events, cancel, all archive error classes, drag-and-drop, result/reopen, persistence and 480 px layout overflow.
- Native GUI verification requires a working Tauri/WebView2 build and an interactive desktop session. Check `IMPLEMENTATION_STATUS.md` for the exact verification result on the build machine used for this release.

<div dir="rtl">

## نمای کلی نسخهٔ ۰٫۴٫۰

- سه گزینهٔ اصلی در صفحهٔ آغاز: **انتخاب پوشه**، **انتخاب فایل فشرده** و **کشیدن و رها کردن**.
- انتخابگر بومی برای فایل‌های فشرده با فیلتر ZIP، 7z، TAR، TGZ، GZ، XZ، BZ2 و ZST و گزینهٔ «همهٔ فایل‌ها». امضای واقعی فایل همیشه بررسی می‌شود و RAR با پیام روشن رد می‌شود.
- کنترل‌های اسکن شامل حالت هوشمند (پیش‌فرض)، کامل یا سفارشی با الگوهای include، محدودیت حافظهٔ هر دسته، تعداد هسته‌های پردازش، سقف آرشیو و تغییر حالت روشن/تاریک است.
- تحلیل‌های اخیر و روند سلامت: فقط اسکن‌هایی که ذخیرهٔ مسیر و نتیجه را برایشان فعال کرده‌اید در `history.json` محلی (حداکثر ۲۰ مورد، نوشتن اتمیک) در پوشهٔ دادهٔ برنامه ذخیره می‌شود و صفحهٔ آغاز پروژه‌های اخیر، امتیاز، تعداد یافته و نمودار واقعی روند سلامت را نشان می‌دهد. با کلیک روی هر مورد همان مسیر دوباره بررسی می‌شود. این تاریخچه هرگز آپلود نمی‌شود.
- پیشرفت واقعی در مراحل اعتبارسنجی، خواندن، کشف، آماده‌سازی، نمایه‌سازی، تحلیل، ساخت گزارش، پاک‌سازی و پایان، همراه با سرعت پردازش، زمان تقریبی باقی‌مانده و دکمهٔ **لغو**. لغو یا خطا گزارش قبلی را تغییر نمی‌دهد و فایل‌های موقت را پاک می‌کند.
- خطاهای دوزبانه برای همهٔ خطاهای پوشه، فایل فشرده، رمز، محدودیت ایمنی، مسیر ناامن، فایل خالی، شلوغی، لغو و ذخیره.
- گزارش HTML دقیقاً همان گزارش موتور اصلی با پروژه‌ها، امتیاز سلامت هر پروژه، آمار پوشش و تحلیل جریانی است و هیچ مسیر موقتی در آن نوشته نمی‌شود.

</div>
