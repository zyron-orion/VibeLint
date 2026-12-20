# VibeLint v0.3.0 release notes

[Desktop quick start](desktop.md) · [AI privacy and configuration](ai.md)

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
- **Optional AI review (opt-in)**: `vibelint scan . --ai` previews exact outgoing JSON and confirms before sending to `https://vibelint.zyrondev.ir/v1/review`. Three levels: summary counts, sanitized findings (`--ai-mode findings`), and contextual review of one finding with a minimal redacted snippet (`--ai-mode context --ai-finding ID --ai-goal explain|fix|prompt`). The bilingual dashboard AI panel adds level/finding/goal/snippet controls, exact preview, consent checkbox, loading, cancel, retry, quota/unavailable messages, copy response and copy repair prompt, with safe text-only rendering and offline-first behavior. The Cloudflare Worker (`gateway/`) validates strict schemas, supports primary and backup OpenAI-compatible providers with bounded single-attempt fallback, enforces per-IP hourly and global daily quotas in a SQLite Durable Object and deploys through a manual workflow. Full details, privacy, redaction, limits and operator instructions are in `docs/ai.md`.
- **Expanded platform builds in CI**: Linux x86_64 musl, Linux ARM64 musl, macOS x86_64 and experimental Windows ARM64, in addition to the existing Linux x86_64, Windows x86_64 and macOS ARM64 targets.
- **New documentation**: health score, share cards, roast mode, optional AI review (`docs/ai.md`), GitHub Action, installation, badges, website and these release notes. Rewritten bilingual README with a 1280×640 social preview and real screenshots/cards.

### Compatibility

- `schema_version` remains `"1.0"`. The JSON report gains two **optional additive** properties: `health` and `roast` (present only with `--roast`). Existing consumers that ignore unknown properties keep working; the schema file documents both.
- CLI behavior and exit codes are preserved. New flags are additive: `--roast`, `--lang`, `--roast-seed`, `--card`, `--card-theme`, `--card-size`, `--project-name`, `--badge`, `--ai`, `--ai-confirm`, `--ai-mode`, `--ai-finding`, `--ai-goal`.
- `tool_version` is now `0.3.0`; the existing test expectations for the version were updated.
- All 150 tests from v0.2.0 remain and pass. New tests cover health scoring, roast mode, cards and badges, installers, the GitHub Action, AI payload/redaction/consent, the gateway protocol/failover/quota logic and mocked dashboard AI flows.
- New dependencies: `resvg` 0.51 (with `usvg`, `tiny-skia`, `fontdb` transitively) for local SVG rasterization and `png` 0.18 for deterministic PNG encoding. Both are pure Rust, no network use. Optional AI review uses the system `curl`; no new Rust TLS dependency was added.

### Upgrade notes

- Release asset names for existing targets are unchanged.
- New assets: `vibelint-Linux-X64-MUSL`, `vibelint-Linux-ARM64-MUSL`, `vibelint-macOS-X64` (required by the release script) and `vibelint-Windows-ARM64.exe` (optional, experimental).
- `--output`, `--card` and `--badge` all refuse to overwrite existing files; remove or choose a new name.

### Verification summary

See the release assets and SHA256SUMS for available binaries. AI review requires a working gateway and user consent.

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
- **بررسی اختیاری با هوش مصنوعی (Opt-in)**: دستور `vibelint scan . --ai` پیش از ارسال، بدنهٔ دقیق JSON را نمایش می‌دهد و تأیید می‌گیرد. سه سطح دارد: خلاصهٔ شمارش‌ها، یافته‌های پاک‌سازی‌شده (`--ai-mode findings`) و بررسی زمینه‌ای یک یافته با قطعهٔ کد کوتاه و پاک‌سازی‌شده (`--ai-mode context --ai-finding ID --ai-goal explain|fix|prompt`). پنل AI داشبورد دوزبانه انتخاب سطح/یافته/هدف/قطعهٔ کد، پیش‌نمایش دقیق، تأیید صریح، نمایش بارگذاری، لغو، تلاش دوباره، پیام سهمیه یا در دسترس نبودن سرویس، کپی پاسخ و کپی پرامپت تعمیر را دارد و پاسخ مدل را فقط به‌صورت متن امن نشان می‌دهد. Worker کلادفلر در `gateway/` طرح‌وارهٔ سخت‌گیرانه را اعتبارسنجی می‌کند، از سرویس‌دهندهٔ اصلی و پشتیبان سازگار با OpenAI با تلاش محدود و بدون حلقه استفاده می‌کند و سهمیهٔ ساعتی هر IP و روزانهٔ کل را در Durable Object پایگاه‌داده SQLite اعمال می‌کند. جزئیات داده‌ها، حریم خصوصی، پاک‌سازی، هزینه و راهنمای گرداننده در `docs/ai.md` است.
- **پلتفرم‌های بیشتر در CI**: لینوکس x86_64 musl، لینوکس ARM64 musl، مک x86_64 و ویندوز ARM64 آزمایشی، علاوه بر اهداف قبلی لینوکس x86_64، ویندوز x86_64 و مک ARM64.
- **مستندات جدید**: امتیاز سلامت، کارت‌ها، رست، بررسی اختیاری AI (`docs/ai.md`)، اکشن گیت‌هاب، نصب، بج‌ها، وب‌سایت و همین یادداشت‌های انتشار. بازنویسی README دوزبانه همراه با تصویر پیش‌نمایش اجتماعی ۱۲۸۰×۶۴۰، اسکرین‌شات‌ها و کارت‌های واقعی.

### سازگاری

- `schema_version` همان `"1.0"` است. گزارش JSON دو ویژگی **اختیاری و افزایشی** گرفته است: `health` و `roast` (فقط با `--roast`). مصرف‌کننده‌های قبلی که ویژگی‌های ناشناخته را نادیده می‌گیرند همچنان کار می‌کنند و اسکیما هر دو را مستند کرده است.
- رفتار CLI و کدهای خروج حفظ شده‌اند. فلگ‌های جدید افزایشی هستند: `--roast`، `--lang`، `--roast-seed`، `--card`، `--card-theme`، `--card-size`، `--project-name`، `--badge`، `--ai`، `--ai-confirm`، `--ai-mode`، `--ai-finding`، `--ai-goal`.
- `tool_version` اکنون `0.3.0` است و انتظار نسخه در تست‌های قبلی به‌روزرسانی شد.
- هر ۱۵۰ تست نسخهٔ ۰٫۲٫۰ حفظ شده و پاس می‌شوند. تست‌های جدید امتیاز سلامت، رست، کارت‌ها و بج‌ها، نصب‌کننده‌ها، اکشن گیت‌هاب، دادهٔ AI/پاک‌سازی/رضایت، منطق پروتکل/پشتیبان/سهمیهٔ دروازه و جریان‌های AI داشبورد با پاسخ ساختگی را پوشش می‌دهند.
- وابستگی‌های جدید: `resvg` 0.51 (با `usvg`، `tiny-skia` و `fontdb`) برای رستر کردن محلی SVG و `png` 0.18 برای کدگذاری قطعی PNG. هر دو کاملاً Rust و بدون استفاده از شبکه هستند. بررسی اختیاری AI از `curl` سیستم استفاده می‌کند و وابستگی TLS جدیدی به Rust اضافه نشده است.

### نکات ارتقا

- نام فایل‌های انتشار اهداف قبلی تغییری نکرده است.
- فایل‌های جدید: `vibelint-Linux-X64-MUSL`، `vibelint-Linux-ARM64-MUSL`، `vibelint-macOS-X64` (لازم برای اسکریپت انتشار) و `vibelint-Windows-ARM64.exe` (اختیاری، آزمایشی).
- `--output`، `--card` و `--badge` همگی از بازنویسی فایل موجود خودداری می‌کنند؛ فایل قبلی را حذف کنید یا نام تازه‌ای بدهید.

### خلاصهٔ راستی‌آزمایی

نسخه‌های قابل دانلود و فایل بررسی صحت در صفحهٔ انتشار قرار دارند. بررسی هوش مصنوعی اختیاری است و به درگاه فعال و رضایت کاربر نیاز دارد.
