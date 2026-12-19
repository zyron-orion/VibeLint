# VibeLint v0.3.0 release notes

Prepared locally. Not published: no tag, GitHub release, package, push or deployment was performed.

## English

### Highlights

- **Project health score (`health-v1.0`)**: a deterministic, explainable 0 to 100 score with letter grades (A+ to F), per-category and per-rule breakdown, contributions, explanations and suggestions. Size-aware normalization, smoothing, explicit `insufficient` and `partial` (provisional, capped at 94) states, and full documentation in `docs/health-score.md`.
- **Shareable result cards**: local PNG and SVG export with `vibelint scan . --card report.png|report.svg`, two themes (cream / chocolate), two sizes (1200×630, 1080×1080), English and Persian RTL typography, bundled OFL fonts, privacy-safe defaults and a preview/export studio inside the HTML dashboard.
- **Roast My Code**: offline, template-based humor with 77 original messages per language (154 total) across 11 categories, deterministic default selection, optional `--roast-seed`, non-mocking treatment of partial or insufficient scans, plus a working dashboard button.
- **GitHub Action**: composite action at the repository root with scan/diff modes, configurable base, `fail-on` and `min-health-score` gates, roast/language inputs, HTML artifact upload, job summary, machine-readable outputs and opt-in PR comments.
- **One-line installation**: `install.sh` and `install.ps1` with OS/CPU detection, SHA-256 verification, atomic install, safe upgrades, no sudo/admin requirement and no shell-file edits.
- **Local SVG badges**: `--badge [KIND=]FILE` for health, grade, dead code, duplicates, complexity and dependency counts.
- **New landing page**: a static, accessible, bilingual, light/dark product site in `site/` with real recorded demo data and a manual-only GitHub Pages workflow.
- **Dashboard upgrade**: health score panel, category cards with "Why this score?", share-card studio (PNG/SVG download works offline), Roast My Code card, insufficient/partial states, and a refreshed bilingual layout.
- **Expanded platform builds in CI**: Linux x86_64 musl, Linux ARM64 musl, macOS x86_64 and experimental Windows ARM64, in addition to the existing Linux x86_64, Windows x86_64 and macOS ARM64 targets.
- **New documentation**: health score, share cards, roast mode, GitHub Action, installation, badges, website and these release notes. Rewritten bilingual README with a 1280×640 social preview and real screenshots/cards.

### Compatibility

- `schema_version` remains `"1.0"`. The JSON report gains two **optional additive** properties: `health` and `roast` (present only with `--roast`). Existing consumers that ignore unknown properties keep working; the schema file documents both.
- CLI behavior and exit codes are preserved. New flags are additive: `--roast`, `--lang`, `--roast-seed`, `--card`, `--card-theme`, `--card-size`, `--project-name`, `--badge`.
- `tool_version` is now `0.3.0`; the existing test expectations for the version were updated.
- All 150 tests from v0.2.0 remain and pass. New tests cover health scoring, roast mode, cards and badges, installers and the GitHub Action.
- New dependencies: `resvg` 0.51 (with `usvg`, `tiny-skia`, `fontdb` transitively) for local SVG rasterization and `png` 0.18 for deterministic PNG encoding. Both are pure Rust, no network use.

### Upgrade notes

- Release asset names for existing targets are unchanged.
- New assets: `vibelint-Linux-X64-MUSL`, `vibelint-Linux-ARM64-MUSL`, `vibelint-macOS-X64` (required by the release script) and `vibelint-Windows-ARM64.exe` (optional, experimental).
- `--output`, `--card` and `--badge` all refuse to overwrite existing files; remove or choose a new name.

### Verification summary

See `REVIEW.md` for exact commands, counts, performance measurements, platform status and the list of items that were not verified (GitHub-hosted runners, actual release downloads, Pages deployment, new cross-compiled targets, PowerShell 7 parity).

## فارسی

### نکات برجسته

- **امتیاز سلامت پروژه (`health-v1.0`)**: نمرهٔ قطعی و قابل توضیح از ۰ تا ۱۰۰ با نمرهٔ حرفی A+ تا F، تفکیک هر دسته و هر قانون، سهم هر دسته در نمرهٔ کل، توضیح و پیشنهاد. نرمال‌سازی متناسب با اندازهٔ پروژه، هموارسازی، حالت‌های صریح «دادهٔ ناکافی» و «ناقص» (موقت، حداکثر ۹۴) و مستندات کامل در `docs/health-score.md`.
- **کارت‌های نتیجهٔ قابل اشتراک**: خروجی محلی PNG و SVG با `vibelint scan . --card report.png|report.svg`، دو تم (کرم / شکلاتی)، دو اندازه (۱۲۰۰×۶۳۰ و ۱۰۸۰×۱۰۸۰)، تایپوگرافی فارسی راست‌به‌چپ و انگلیسی، فونت‌های همراه با مجوز OFL، حریم خصوصی پیش‌فرض و استودیوی پیش‌نمایش و دانلود داخل داشبورد HTML.
- **رست کد**: شوخی آفلاین و قالبی با ۷۷ پیام اصیل برای هر زبان (مجموعاً ۱۵۴) در ۱۱ دسته، انتخاب پیش‌فرض قطعی، `--roast-seed` اختیاری، رفتار غیرتوهین‌آمیز با اسکن ناقص یا کم‌داده و دکمهٔ عملی در داشبورد.
- **اکشن گیت‌هاب**: اکشن مرکب در ریشهٔ مخزن با حالت‌های scan و diff، مرجع پایهٔ قابل تنظیم، دروازه‌های `fail-on` و `min-health-score`، ورودی‌های رست و زبان، آپلود آرتیفکت HTML، خلاصهٔ جاب، خروجی‌های ماشین‌خوان و کامنت اختیاری پول‌ریکوئست.
- **نصب تک‌خطی**: `install.sh` و `install.ps1` با تشخیص سیستم‌عامل و پردازنده، بررسی SHA-256، نصب اتمیک، ارتقای ایمن، بدون نیاز به sudo یا مدیر و بدون دست زدن به فایل‌های شل.
- **بج‌های SVG محلی**: `--badge [KIND=]FILE` برای سلامت، نمره، کد مرده، تکرار، پیچیدگی و تعداد مشکلات وابستگی.
- **صفحهٔ معرفی جدید**: سایت ایستا، دسترس‌پذیر، دوزبانه و روشن/تیره در `site/` با داده‌های نمایشی واقعی و ورک‌فلوی دستی GitHub Pages.
- **ارتقای داشبورد**: پنل امتیاز سلامت، کارت‌های دسته با «چرا این نمره؟»، استودیوی کارت اشتراکی (دانلود آفلاین PNG و SVG)، کارت رست کد، حالت‌های ناقص و کم‌داده و چیدمان دوزبانهٔ به‌روز.
- **پلتفرم‌های بیشتر در CI**: لینوکس x86_64 musl، لینوکس ARM64 musl، مک x86_64 و ویندوز ARM64 آزمایشی، علاوه بر اهداف قبلی لینوکس x86_64، ویندوز x86_64 و مک ARM64.
- **مستندات جدید**: امتیاز سلامت، کارت‌ها، رست، اکشن گیت‌هاب، نصب، بج‌ها، وب‌سایت و همین یادداشت‌های انتشار. بازنویسی README دوزبانه همراه با تصویر پیش‌نمایش اجتماعی ۱۲۸۰×۶۴۰، اسکرین‌شات‌ها و کارت‌های واقعی.

### سازگاری

- `schema_version` همان `"1.0"` است. گزارش JSON دو ویژگی **اختیاری و افزایشی** گرفته است: `health` و `roast` (فقط با `--roast`). مصرف‌کننده‌های قبلی که ویژگی‌های ناشناخته را نادیده می‌گیرند همچنان کار می‌کنند و اسکیما هر دو را مستند کرده است.
- رفتار CLI و کدهای خروج حفظ شده‌اند. فلگ‌های جدید افزایشی هستند: `--roast`، `--lang`، `--roast-seed`، `--card`، `--card-theme`، `--card-size`، `--project-name`، `--badge`.
- `tool_version` اکنون `0.3.0` است و انتظار نسخه در تست‌های قبلی به‌روزرسانی شد.
- هر ۱۵۰ تست نسخهٔ ۰٫۲٫۰ حفظ شده و پاس می‌شوند. تست‌های جدید امتیاز سلامت، رست، کارت‌ها و بج‌ها، نصب‌کننده‌ها و اکشن گیت‌هاب را پوشش می‌دهند.
- وابستگی‌های جدید: `resvg` 0.51 (با `usvg`، `tiny-skia` و `fontdb`) برای رستر کردن محلی SVG و `png` 0.18 برای کدگذاری قطعی PNG. هر دو کاملاً Rust و بدون استفاده از شبکه هستند.

### نکات ارتقا

- نام فایل‌های انتشار اهداف قبلی تغییری نکرده است.
- فایل‌های جدید: `vibelint-Linux-X64-MUSL`، `vibelint-Linux-ARM64-MUSL`، `vibelint-macOS-X64` (لازم برای اسکریپت انتشار) و `vibelint-Windows-ARM64.exe` (اختیاری، آزمایشی).
- `--output`، `--card` و `--badge` همگی از بازنویسی فایل موجود خودداری می‌کنند؛ فایل قبلی را حذف کنید یا نام تازه‌ای بدهید.

### خلاصهٔ راستی‌آزمایی

برای دستورها، تعداد تست‌ها، اندازه‌گیری‌های کارایی، وضعیت پلتفرم‌ها و فهرست موارد راستی‌آزمایی‌نشده (رانرهای میزبان گیت‌هاب، دانلود واقعی فایل‌های انتشار، استقرار Pages، اهداف کراس‌کامپایل جدید و برابری PowerShell 7) به `REVIEW.md` مراجعه کنید.
