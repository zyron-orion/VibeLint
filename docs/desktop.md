# VibeLint Desktop

The desktop launcher runs a full project scan using the Rust engine. It uses the same project settings, ignore rules, coverage reporting and HTML dashboard as the CLI. Git comparisons, MCP, automation and export options remain available from the CLI.

## Windows quick start

1. Extract the entire Windows x64 archive to a folder. Keep any included DLLs beside `VibeLint.exe`.
2. Open `VibeLint.exe`. The portable build requires the [Microsoft Edge WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/). No Rust or CLI installation is needed.
3. Select English or فارسی. Drop one project folder onto the window or click **Choose folder**.
4. Click **Scan project**. When the scan completes, the report opens in the default application for HTML files. If it does not appear, click **Open dashboard** or open the path displayed under the result in a browser.

![Desktop launcher in English](assets/screenshots/desktop-en.png)

## Linux x64

Extract the desktop tarball and launch the VibeLint executable. This build targets Ubuntu 24.04 or compatible distributions with GTK 3, WebKitGTK 4.1, xdg-open and a desktop file picker (XDG portal or Zenity).

## Reports and privacy

On Windows the latest report is stored at `%LOCALAPPDATA%\ir.zyrondev.vibelint\latest.html`. A successful scan replaces that file. Copy it elsewhere first to keep a previous report. Report files can contain project identifiers and code details. Delete the file when you no longer need it. An empty folder or invalid configuration leaves the previous file unchanged.

The launcher never submits code for AI analysis. The dashboard provides the optional review controls and requires confirmation before sending anything. They require a working deployed gateway.

## Build from source

Install Rust and the [Tauri v2 prerequisites](https://v2.tauri.app/start/prerequisites/) for your system. From the repository root run

```sh
cargo build --release --locked --manifest-path desktop/Cargo.toml
```

Look in `desktop/target/release` for the desktop binary. Include any WebView2 loader DLL emitted alongside a Windows build. Desktop has its own manifest and lockfile to keep the CLI independent of WebView libraries. The frontend consists of local static assets and requires no JavaScript build step.

Run `cargo test --locked --test desktop` for the native scan integration. For the frontend install the dependencies in `scripts/web-tests` and set `CHROME_PATH` to a Chromium binary before running `node scripts/web-tests/desktop.mjs`. This test simulates Tauri IPC. Test file selection, drag and drop and browser launching on a native desktop before signing a release.

<div dir="rtl">

## راهنمای ویندوز

۱. فایل زیپ ویندوز را کامل استخراج کنید. فایل‌های همراه را کنار برنامه نگه دارید.

۲. روی <code>VibeLint.exe</code> دوبار کلیک کنید و زبان فارسی را انتخاب کنید.

۳. پوشهٔ پروژه را روی پنجره رها کنید یا دکمهٔ «انتخاب پوشه» را بزنید.

۴. روی «اسکن پروژه» کلیک کنید. گزارش در مرورگر باز می‌شود. برای مشاهدهٔ دوباره، دکمهٔ «باز کردن داشبورد» را بزنید.

گزارش جدید جایگزین گزارش قبلی می‌شود. برای نگهداری گزارش قبلی، قبل از اسکن بعدی از فایل آن کپی بگیرید. اسکن آفلاین است و استفاده از هوش مصنوعی اختیاری است.

![نمای فارسی برنامه](assets/screenshots/desktop-fa.png)

</div>
