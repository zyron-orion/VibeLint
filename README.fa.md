<p align="center">
  <img src="docs/assets/social-preview.png" alt="وایب‌لینت: هوش مصنوعی کد می‌نویسد. کی خرابکاری را جمع می‌کند؟" width="100%">
</p>

<h1 align="center">وایب‌لینت (VibeLint)</h1>

<p align="center"><strong>هوش مصنوعی کد می‌نویسد. کی خرابکاری را جمع می‌کند؟</strong></p>

<p align="center">
  <a href="https://github.com/zyron-orion/VibeLint/releases/latest"><img alt="آخرین انتشار" src="https://img.shields.io/github/v/release/zyron-orion/VibeLint?color=FF7A21&label=release"></a>
  <a href="LICENSE"><img alt="مجوز MIT" src="https://img.shields.io/badge/license-MIT-241B16"></a>
  <a href="https://github.com/zyron-orion/VibeLint/actions/workflows/ci.yml"><img alt="وضعیت CI" src="https://github.com/zyron-orion/VibeLint/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <img alt="پلتفرم‌ها: لینوکس، مک، ویندوز" src="https://img.shields.io/badge/platforms-Linux%20%7C%20macOS%20%7C%20Windows-241B16">
  <img alt="Rust 1.97 یا جدیدتر" src="https://img.shields.io/badge/Rust-1.97%2B-FF7A21?logo=rust&logoColor=white">
</p>

<p align="center"><a href="README.md">English</a> &nbsp;|&nbsp; <strong>فارسی</strong> &nbsp;·&nbsp; <a href="README.md#فارسی">نسخهٔ فارسی در صفحهٔ اصلی مخزن</a></p>

---

**وایب‌لینت (VibeLint)** یک بازبین سریع و کاملاً آفلاین برای کدبیس بعد از یک جلسه کدنویسی است. این ابزار کد مرده، کد تکراری ساختاری، پیچیدگی بیش از حد، چرخه‌های وابستگی زمان اجرا و وابستگی‌های مستقیم بلااستفاده را در هشت زبان پیدا می‌کند، به سلامت پروژه امتیاز می‌دهد، درخت کاری را با یک مرجع گیت مقایسه می‌کند و گزارش‌ها، کارت‌های اشتراکی و بج‌ها را کاملاً روی دستگاه شما می‌سازد.

- **بدون شبکه، بدون اجرای کد شما.** فایل‌های مخزن فقط به‌عنوان داده خوانده می‌شوند. وایب‌لینت هیچ اسکریپت پروژه، `build.rs`، ماکرو، Cargo، npm یا ابزار مخزن را اجرا نمی‌کند و هیچ‌وقت چیزی را checkout، reset یا commit نمی‌کند.
- **قطعی بودن ذاتی.** خروجی مرتب است و به ترتیب پیمایش و تعداد رشته‌ها وابسته نیست. JSON هیچ زمان، مدت یا مسیر مطلق میزبان ندارد.
- **یک مدل داده، شش قالب خروجی.** `text`، `compact`، `json`، `markdown`، `html` و `prompt` همه از یک گزارش می‌آیند و همه امتیاز سلامت پروژه (`health-v1.0`) را همراه دارند.

```sh
cargo install --path . --locked
vibelint scan . --format compact
vibelint scan . --format html -o report.html
```

<p align="center">
  <img src="docs/dashboard-fa.png" alt="داشبورد آفلاین وایب‌لینت نسخهٔ ۰٫۳٫۰ با پنل امتیاز سلامت، تفکیک دسته‌ها، استودیوی کارت اشتراکی و فهرست یافته‌ها" width="100%">
</p>

## شروع سریع

| می‌خواهم... | دستور |
| --- | --- |
| پوشهٔ فعلی را اسکن کنم | `vibelint scan . --format compact` |
| داشبورد آفلاین را باز کنم | `vibelint scan . --format html -o report.html` |
| تغییرات را قبل از کامیت ببینم | `vibelint diff . --base HEAD --format html -o changes.html` |
| در CI روی مشکلات جدید خطا بدهم | `vibelint diff . --base origin/main --fail-on medium --format json` |
| رست فارسی بگیرم | `vibelint scan . --roast --lang fa` |
| کارت اشتراکی بسازم | `vibelint scan . --card report.png --card-theme dark` |
| بج README بسازم | `vibelint scan . --badge health.svg` |
| وایب‌لینت را به دستیار کدنویسی بدهم | `vibelint mcp --stdio --root /absolute/path/to/project` |

گزارش HTML یک فایل مستقل و کاملاً آفلاین است. آن را در مرورگر باز کنید و از بالای صفحه بین **English** و **فارسی** جابه‌جا شوید؛ فیلترها و جزئیات بازشده حفظ می‌شوند. با کلید `/` جست‌وجو کنید، روی نمودارها یا ردیف‌ها بزنید تا فیلتر شوند و با کلیک روی هر یافته شواهد و پیشنهاد بررسی بعدی را ببینید. از استودیوی داخلی، کارت اشتراکی PNG یا SVG بگیرید. همه‌چیز از `file://` و بدون سرور و بدون درخواست خارجی کار می‌کند.

## امتیاز سلامت پروژه (جدید در ۰٫۳٫۰)

هر گزارش یک نمرهٔ قطعی از ۰ تا ۱۰۰ با نمرهٔ حرفی، تفکیک دسته‌ها و توضیح قابل بازبینی دارد.

| نمره | بازه | معنی |
| --- | --- | --- |
| `A+` | ۹۵ تا ۱۰۰ | عالی |
| `A` | ۹۰ تا ۹۴ | خیلی خوب |
| `B` | ۸۰ تا ۸۹ | خوب |
| `C` | ۷۰ تا ۷۹ | نیاز به بهبود |
| `D` | ۶۰ تا ۶۹ | ضعیف |
| `F` | ۰ تا ۵۹ | بحرانی |

- چهار دستهٔ وزن‌دار: کد مرده (۳۰)، کد تکراری (۲۰)، پیچیدگی (۲۰)، وابستگی‌ها (۳۰).
- یافته‌ها بر اساس شدت، اطمینان و بزرگی (اندازهٔ گروه تکراری، پیچیدگی بالاتر از حد، تعداد ماژول‌های چرخه) وزن می‌گیرند و بر واحدهای متناسب با اندازهٔ پروژه با هموارسازی تقسیم می‌شوند؛ پس پروژهٔ بزرگ فقط به‌خاطر بزرگی جریمه نمی‌شود.
- قانون‌های غیرقابل اندازه‌گیری با ذکر دلیل «قابل اعمال نیست» علامت می‌خورند و بی‌صدا ۱۰۰ نمی‌گیرند.
- پروژه‌های خالی، خیلی کوچک (کمتر از ۳۰ خط منطقی) یا کاملاً ناموفق در تحلیل، «دادهٔ ناکافی» با `score: null` می‌گیرند، نه ۱۰۰.
- تحلیل ناقص نمرهٔ «موقت» با سقف ۹۴ می‌دهد.
- `--only` دسته‌های غیرفعال را علامت می‌زند و از وزن‌دهی خارج می‌کند.

```sh
vibelint scan . --format json | python -c "import json,sys; h=json.load(sys.stdin)['health']; print(h['score'], h['grade'], h['status'])"
```

مدل کامل، فرمول‌ها، مثال‌های عددی و محدودیت‌ها در [docs/health-score.md](docs/health-score.md) آمده است. امتیاز فقط نشان‌دهندهٔ مشکلاتی است که وایب‌لینت می‌تواند تشخیص دهد و تضمینی برای درستی، امنیت، عملکرد یا کیفیت کلی نرم‌افزار نیست.

## کارت اشتراکی، بج و رست کد

**کارت اشتراکی** با `--card FILE.png|FILE.svg` به‌صورت محلی و با فونت‌های همراه Vazirmatn و JetBrains Mono ساخته می‌شود؛ بدون API تصویر و بدون شبکه. دو تم (کرم روشن و شکلاتی تیره)، دو اندازه (۱۲۰۰×۶۳۰ اجتماعی و ۱۰۸۰×۱۰۸۰ مربع)، انگلیسی و فارسی راست‌به‌چپ، `--project-name` اختیاری (پیش‌فرض خالی) و `--roast` اختیاری. کارت هیچ کد سورس، مسیر یا نام کاربری ندارد.

![نمونهٔ کارت اشتراکی وایب‌لینت](docs/assets/cards/polyglot-en-dark.png)

نمونه‌های واقعی بیشتر، شامل کارت فارسی و مربع، در [docs/assets/cards/](docs/assets/cards/) هستند. راهنما: [docs/share-cards.md](docs/share-cards.md).

**بج‌ها** با `--badge [KIND=]FILE` خروجی SVG قطعی و دسترس‌پذیر با `<title>`، رنگ‌بندی دقیق نمره و حالت صریح «دادهٔ ناکافی» می‌سازند؛ بدون جاوااسکریپت و بدون ارجاع خارجی. راهنما: [docs/badges.md](docs/badges.md).

```sh
vibelint scan . --badge health.svg --badge grade=grade.svg --badge dead=dead.svg
```

**رست کد** (`--roast`، `--lang en|fa`، `--roast-seed N`) یک موتور شوخی قالبی و آفلاین است: ۷۷ پیام اصیل برای هر زبان در ۱۱ دسته که از روی یافته‌های غالب واقعی انتخاب می‌شوند. از LLM یا شبکه استفاده نمی‌کند، یافتهٔ الکی نمی‌سازد و اسکن ناقص یا خالی را مسخره نمی‌کند. داشبورد HTML هم دکمهٔ عملی **رست کد** دارد. راهنما: [docs/roast-mode.md](docs/roast-mode.md).

## قوانین و زبان‌های پشتیبانی‌شده

| قانون | شدت پیش‌فرض | دسته | چه چیزی را گزارش می‌کند |
| --- | --- | --- | --- |
| `DEAD001` | متوسط | کد مرده | ماژولی که از هیچ نقطهٔ ورود شناخته‌شده‌ای در دسترس نیست؛ زنجیره‌های قطع‌شده یک یافته با شواهد هستند. |
| `DEAD002` | کم | کد مرده | تابع آزاد خصوصی Rust، تابع غیرخارجی JS/TS، تابع داخلی Python/Go یا متد خصوصی Java بدون ارجاع حل‌شده. |
| `DUP001` | متوسط | کد تکراری | بدنهٔ توابع هم‌خانواده با دنبالهٔ توکنی استانداردشده یکسان. فقط تطبیق ساختاری است؛ رفتار ممکن است متفاوت باشد. |
| `CPLX001` | کم | پیچیدگی | پیچیدگی حلقه‌ای هر تابع، فقط وقتی اکیداً بالاتر از `max_complexity` (پیش‌فرض ۱۰) باشد. |
| `DEP001` | متوسط | وابستگی‌ها | چرخه‌های import زمان اجرا در JS/TS، Python، Go و Java همراه با مسیر بستهٔ واقعی. |
| `DEP002` | کم | وابستگی‌ها | وابستگی‌های مستقیم زمان اجرا در `package.json` که هیچ فایل تحلیل‌شده‌ای import نمی‌کند، فقط وقتی شواهد کامل باشد. |

| خانواده | پارسر | توضیح |
| --- | --- | --- |
| Rust (`.rs`) | `syn` 2 | دسترسی‌پذیری ماژول، توابع آزاد خصوصی، تکرار، پیچیدگی. `mod` هرگز چرخهٔ زمان اجرا نیست. |
| JavaScript، TypeScript، JSX، TSX | Oxc 0.158 | هر شش قانون، شامل مسیرهای `tsconfig`، barrel، چرخه‌های زمان اجرا و وابستگی‌های بلااستفادهٔ `package.json`. |
| Python (`.py`، `.pyi`) | tree-sitter | دسترسی‌پذیری، توابع خصوصی ماژول، تکرار، پیچیدگی، چرخه‌های import زمان اجرا. |
| Go (`.go`، `go.mod`) | tree-sitter | دسترسی‌پذیری پکیج از `main` و تست‌ها، توابع و متدهای exportنشده، تکرار، پیچیدگی، چرخه‌های import پکیج. |
| Java (`.java`) | tree-sitter | دسترسی‌پذیری پکیج، متدهای خصوصی، تکرار، پیچیدگی، چرخه‌های ارجاع زمان اجرا بین پکیج‌ها. |

همهٔ پارسرها داخل فایل اجرایی کامپایل شده‌اند و نصب این زبان‌ها لازم نیست. ماتریس کامل در [docs/rules-coverage.md](docs/rules-coverage.md) و نتایج دقت در [docs/accuracy.md](docs/accuracy.md) است.

## مقایسه با گیت

```sh
vibelint diff . --base HEAD --format html -o changes.html
vibelint diff . --base origin/main --fail-on medium --format json
```

`diff` درخت کامیت پایه را (بدون checkout، با `gix`) با درخت کاری (فایل‌های stage شده، تغییرات stage نشده و فایل‌های untracked مجاز) مقایسه می‌کند. یافته‌ها با هویت‌های مستقل از شماره خط به چهار وضعیت `introduced`، `existing`، `resolved` و `unknown` تقسیم می‌شوند و تغییر نام فایل‌های هم‌محتوا با هش محتوا تشخیص داده می‌شود. اگر آخرین import یک فایل قدیمی را حذف کنید، ماژول مرده در همان فایلی که تغییری نکرده گزارش می‌شود. اگر فایلی تحلیل نشود، مقایسه‌های متأثر `unknown` می‌شوند و کد خروج ۳ است.

## پیکربندی

فایل `vibelint.toml` را در ریشهٔ اسکن بسازید یا با `--config FILE` بدهید. کلیدهای ناشناخته، الگوهای خراب، مسیرهای مطلق یا فرارکننده از ریشه و اعداد خارج از بازه با کد خروج ۲ رد می‌شوند.

```toml
exclude = ["**/generated/**", "fixtures/vendor/**"]
entries = ["src/main.tsx", "crates/app/src/main.rs"]
min_clone_tokens = 20
max_complexity = 10
max_file_bytes = 2097152
```

## مرجع خط فرمان

```
vibelint scan [PATH] [OPTIONS]
vibelint diff [PATH] [--base REV] [OPTIONS]
vibelint mcp --stdio --root ABSOLUTE_DIR
vibelint --help
vibelint --version
```

| گزینه | معنی |
| --- | --- |
| `--format text\|compact\|json\|markdown\|html\|prompt` | قالب خروجی، پیش‌فرض `text`. |
| `-o, --output FILE` | نوشتن گزارش در `FILE` به‌جای خروجی استاندارد. باید داخل ریشهٔ اسکن باشد، از قبل وجود نداشته باشد، symlink یا فایل ورودی تحلیل نباشد. نوشتن اتمیک است. |
| `--threads N` | تعداد رشته‌های کاری از ۱ تا ۲۵۶. JSON برای هر تعداد رشته بایت‌به‌بایت یکسان است. |
| `--no-color` | حذف رنگ ANSI (`NO_COLOR` هم رعایت می‌شود). |
| `--config FILE` | فایل پیکربندی به‌جای `<PATH>/vibelint.toml`. |
| `--only LIST` | دسته‌های جداشده با ویرگول: `dead,duplicates,complexity,deps`. دسته‌های دیگر در امتیاز سلامت «قابل اعمال نیست» می‌شوند. |
| `--fail-on off\|low\|medium\|high` | خروج ۱ وقتی یافتهٔ قابل نمایش به آستانه برسد. در حالت diff فقط یافته‌های `introduced` سنجیده می‌شوند. |
| `--roast`، `--lang en\|fa`، `--roast-seed N` | پیام رست آفلاین، زبان و seed. |
| `--card FILE`، `--card-theme light\|dark`، `--card-size social\|square`، `--project-name NAME` | خروجی کارت اشتراکی. |
| `--badge [KIND=]FILE` | خروجی بج SVG (قابل تکرار). |

کدهای خروج به ترتیب اولویت: **۰** تکمیل بدون رسیدن به آستانه، **۱** رسیدن یافته به `--fail-on`، **۲** خطای آرگومان/پیکربندی، مرجع پایهٔ ناموجود یا خطای مهلک (بدون گزارش)، **۳** تحلیل ناقص (گزارش قابل استفاده هنوز نوشته می‌شود).

## اکشن گیت‌هاب

اکشن مرکب در ریشهٔ مخزن روی push و pull_request اجرا می‌شود، آرتیفکت گزارش HTML می‌سازد، خلاصهٔ جاب می‌نویسد و خروجی‌های `health-score`، `grade`، `total-findings`، `introduced-findings`، `dead-code-count`، `duplicate-count`، `complexity-count`، `analysis-status` و `report-path` را می‌دهد.

```yaml
name: VibeLint
on:
  pull_request:
  push:
    branches: [main]
permissions:
  contents: read
jobs:
  analyze:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
        with:
          fetch-depth: 0
      - uses: zyron-orion/VibeLint@v0.3.0
        with:
          path: .
          mode: diff
          fail-on: high
          roast: false
```

حداقل دسترسی به‌صورت پیش‌فرض (`contents: read`)، بررسی هش SHA-256 فایل اجرایی، بدون `pull_request_target`، بدون تزریق شل، راهنمای صریح برای کلون‌های کم‌عمق و کامنت اختیاری پول‌ریکوئست بدون تکرار. تا وقتی فایل‌های انتشار `v0.3.0` موجود نباشند، با ورودی `vibelint-bin` یک باینری محلی بدهید. مرجع کامل، پنج نمونهٔ ورک‌فلو و تست محلی در [docs/github-action.md](docs/github-action.md).

## سرور MCP

`vibelint mcp --stdio --root /absolute/path/to/project` یک سرور محلی و فقط‌خواندنی Model Context Protocol روی stdio با چهار ابزار `vibelint_scan`، `vibelint_diff`، `vibelint_explain_rule` و `vibelint_get_finding` راه می‌اندازد. هر فراخوانی به ریشهٔ ثابت محدود است. نمونهٔ تنظیمات Cursor، VS Code و Claude Desktop در [docs/mcp/README.md](docs/mcp/README.md).

## نصب

```sh
# لینوکس و مک
curl -fsSL https://raw.githubusercontent.com/zyron-orion/VibeLint/v0.3.0/install.sh | sh

# ویندوز (PowerShell 5.1 یا PowerShell 7)
irm https://raw.githubusercontent.com/zyron-orion/VibeLint/v0.3.0/install.ps1 | iex
```

> این دستورهای تک‌خطی وقتی کار می‌کنند که تگ `v0.3.0` و فایل‌های انتشار آن منتشر شده باشند. اگر هنوز منتشر نشده، از سورس بسازید: `cargo install --git https://github.com/zyron-orion/VibeLint --tag v0.3.0 --locked` یا از کپی محلی `cargo install --path . --locked`.

نصب‌کننده‌ها سیستم‌عامل و پردازنده را تشخیص می‌دهند، SHA-256 را بررسی می‌کنند، بدون sudo یا دسترسی مدیر نصب می‌کنند، نصب را اتمیک انجام می‌دهند و در صورت خطا نصب قبلی را حفظ می‌کنند. فایل‌های شل را تغییر نمی‌دهند و فقط خط PATH را چاپ می‌کنند.

| فایل | پلتفرم | وضعیت |
| --- | --- | --- |
| `vibelint-Windows-X64.exe` | ویندوز x86_64 | ساخته و تست‌شده به‌صورت محلی؛ CI روی `windows-latest` |
| `vibelint-Linux-X64` | لینوکس x86_64 (glibc) | هدف قبلی؛ CI روی `ubuntu-latest` |
| `vibelint-macOS-ARM64` | مک اپل سیلیکون | هدف قبلی؛ CI روی `macos-latest` |
| `vibelint-Linux-X64-MUSL` | لینوکس x86_64 استاتیک musl | جدید؛ در CI ساخته و smoke-test می‌شود، اینجا ساخته نشده |
| `vibelint-Linux-ARM64-MUSL` | لینوکس ARM64 استاتیک musl | جدید، آزمایشی؛ کراس‌کامپایل در CI |
| `vibelint-macOS-X64` | مک اینتل | جدید؛ کراس‌کامپایل در CI |
| `vibelint-Windows-ARM64.exe` | ویندوز ARM64 | جدید، آزمایشی؛ جاب اختیاری CI |

گزینه‌ها (`--version`، `--dir`، `-InstallDir`، `-AddToPath`)، بررسی دستی هش، روش دانلود دستی، حذف نصب و وضعیت دقیق هر هدف در [docs/installation.md](docs/installation.md).

## حریم خصوصی

- تحلیل کاملاً محلی است: پارس، قوانین، امتیاز، کارت‌ها و داشبوردها همه داخل پروسهٔ وایب‌لینت اجرا می‌شوند.
- بدون تله‌متری، آنالیتیکس، حساب کاربری، کلید API یا فراخوانی مدل. هیچ کد سورسی جایی آپلود نمی‌شود.
- فقط‌خواندنی: فایل‌های مخزن داده هستند؛ کد پروژه هرگز اجرا و سورس هرگز ویرایش نمی‌شود.
- تنها نوشتن‌های معمول، خروجی‌هایی هستند که خودتان با `-o`، `--card` و `--badge` درخواست می‌کنید.
- صفحهٔ معرفی در `site/` ایستا است، کوکی و ردیاب ندارد و فونت‌ها را از همان دامنه سرو می‌کند.
- گزارش HTML مسیرها و شواهد پروژه را در خود دارد؛ قبل از اشتراک‌گذاری آن را بررسی کنید.

## محدودیت‌های شناخته‌شده (۰٫۳٫۰)

- `DEAD002` در Rust فقط توابع آزاد خصوصی را پوشش می‌دهد؛ آیتم‌های عمومی، `#[test]`، `#[cfg]`، نام‌های ارجاع‌شده در ماکرو و آیتم‌های `impl`/trait محافظت یا رد می‌شوند. بدنهٔ ماکروها باز نمی‌شود.
- حل import در JS/TS شامل importهای نسبی، مسیرهای `tsconfig`، صادرات پکیج و نقاط ورود رایج Next.js است؛ specifierهای محاسبه‌شده و aliasهای webpack/vite خارج از `tsconfig.json` حل نمی‌شوند و ادعاهای متأثر را با پیام تحلیل سرکوب می‌کنند.
- `DUP001` تطبیق ساختاری توکن است، نه اثبات رفتار یکسان. بدنه‌های خیلی کوچک و ماکروهای مبهم رد می‌شوند.
- `DEP002` فقط `package.json` را و فقط وقتی شواهد import کامل باشد ارزیابی می‌کند.
- امتیاز سلامت فقط بازتاب شش قانون و فایل‌هایی است که وایب‌لینت توانسته پارس کند. شمارش خطوط منطقی تقریبی است و ثابت‌های اشباع و وزن‌ها انتخاب‌های کارشناسی نسخهٔ `health-v1.0` هستند.
- فایل‌های UTF-8 نامعتبر، فایل‌های دارای خطای پارس و فایل‌های بزرگ‌تر از `max_file_bytes` پوشش ناموفق حساب می‌شوند؛ گزارش نوشته می‌شود و کد خروج ۳ است.
- پیمایش، فایل‌های ignore را رعایت می‌کند و `.git`، `node_modules`، `target`، `vendor`، `dist`، `build`، `coverage`، کش‌ها و فایل‌های minified/lock را رد می‌کند. symlink و junction هرگز دنبال نمی‌شوند.
- سرور MCP فقط stdio محلی است. دیمن میزبان، حالت watch یا ویرایش خودکار وجود ندارد.
- دموی صفحهٔ معرفی فقط تحلیل‌های نمونهٔ همراه مخزن را نشان می‌دهد و کد دلخواه را در مرورگر اسکن نمی‌کند.

## توسعه و راستی‌آزمایی

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --release --locked
cargo run --locked -- --help
```

ابزارهای بیشتر در مخزن:

- `python scripts/build_site_demo.py --bin target/release/vibelint` دادهٔ دموی صفحهٔ معرفی، گزارش‌های نمونه و کارت‌های نمونه را از اجرای واقعی بازتولید می‌کند.
- `scripts/test-action-locally.sh` منطق اکشن گیت‌هاب را با باینری محلی اجرا می‌کند.
- `scripts/web-tests/run.mjs` (Playwright و Chrome) صفحهٔ معرفی و داشبورد HTML را در عرض‌ها، زبان‌ها، تم‌ها و دانلودها بررسی می‌کند.
- `examples/gen_bench.rs` پروژهٔ بنچمارک قطعی می‌سازد و `examples/render_social_preview.rs` تصویر `docs/assets/social-preview.png` را می‌سازد.
- `IMPLEMENTATION_STATUS.md` پیشرفت فازبه‌فاز کار ۰٫۳٫۰ را ثبت می‌کند و `REVIEW.md` گزارش راستی‌آزمایی با تعداد تست‌ها، اندازه‌گیری‌های کارایی، ماتریس پلتفرم‌ها و موارد راستی‌آزمایی‌نشده است.

## مستندات

- [امتیاز سلامت](docs/health-score.md)
- [کارت‌های اشتراکی](docs/share-cards.md)
- [رست کد](docs/roast-mode.md)
- [اکشن گیت‌هاب](docs/github-action.md)
- [نصب و پلتفرم‌ها](docs/installation.md)
- [بج‌ها](docs/badges.md)
- [وب‌سایت و GitHub Pages](docs/website.md)
- [یادداشت‌های انتشار ۰٫۳٫۰](docs/release-v0.3.0.md)
- [پوشش قوانین](docs/rules-coverage.md) و [دقت](docs/accuracy.md)
- [راهنمای MCP](docs/mcp/README.md)
- [اسکیمای JSON 1.0](docs/schema/vibelint-report-v1.0.schema.json) و [گزارش‌های نمونه](docs/examples/)
- [تاریخچهٔ تغییرات](CHANGELOG.md)، [راهنمای مشارکت](CONTRIBUTING.md) و [گزارش راستی‌آزمایی](REVIEW.md)

## مشارکت و مجوز

مشارکت شما خوش‌آمد است؛ اول [CONTRIBUTING.md](CONTRIBUTING.md) را بخوانید. مجوز پروژه MIT است ([LICENSE](LICENSE)) و فونت‌های همراه در `src/assets/fonts/` تحت مجوز SIL Open Font License 1.1 هستند (فایل‌های `OFL-Vazirmatn.txt` و `OFL-JetBrainsMono.txt`).
