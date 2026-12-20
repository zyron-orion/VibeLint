(() => {
  "use strict";
  const DATA = window.VIBELINT_DEMO;
  const $ = (sel, root = document) => root.querySelector(sel);
  const $$ = (sel, root = document) => Array.from(root.querySelectorAll(sel));
  const el = (tag, cls, text) => {
    const n = document.createElement(tag);
    if (cls) n.className = cls;
    if (text != null) n.textContent = text;
    return n;
  };

  // ---------- i18n ----------
  const dict = {
    en: {
      "a11y.skip": "Skip to content",
      "nav.menu": "Menu",
      "nav.features": "Features",
      "nav.demo": "Demo",
      "nav.install": "Install",
      "nav.docs": "Documentation",
      "nav.theme": "Toggle color theme",
      "hero.kicker": "OFFLINE CODE REVIEW · RUST CLI",
      "hero.title": "Your AI writes code.\nWho cleans up the mess?",
      "hero.lede": "Find dead code, duplicated logic, excessive complexity, and dependency issues before they reach production.",
      "hero.ctaPrimary": "Get VibeLint",
      "hero.ctaSecondary": "Try the Demo",
      "hero.fact1": "Offline by default. No accounts, no telemetry. Optional AI review sends only the exact payload you approve.",
      "hero.fact2": "Eight languages, six rules, Git diff awareness, and one health score.",
      "hero.fact3": "MIT licensed. One binary. Works offline.",
      "hero.terminalNote": "Recorded from the bundled fixtures with the real VibeLint binary. Nothing is simulated.",
      "copy.label": "Copy",
      "copy.done": "Copied",
      "proof.title": "One HTML file. Every finding, your language.",
      "proof.body": "Every report ships as a single offline file. Health score, category breakdown, share-card studio and a roast button are built in. Switch between English and Persian (RTL) without losing filters.",
      "proof.shotEn": "English dashboard on the polyglot sample",
      "proof.shotFa": "Same report, Persian RTL layout",
      "demo.title": "Open the hood on real reports",
      "demo.lede": "Five bundled sample projects, analysed by the actual VibeLint 0.3.0 engine. Switch projects, filter findings, try the roast and preview a real share card. Nothing is uploaded or scanned in your browser.",
      "demo.sampleLabel": "SAMPLE ANALYSES · BUNDLED FIXTURES · NO LIVE SCANNING",
      "demo.findingsTitle": "Findings",
      "demo.roastTitle": "Roast My Code",
      "demo.roastToggle": "Enable",
      "demo.roastHint": "Offline, template-based, and only chosen when it matches the findings.",
      "demo.roastAgain": "Another roast",
      "demo.cardTitle": "Shareable card",
      "demo.cardLight": "Light",
      "demo.cardDark": "Dark",
      "demo.cardHint": "Rendered locally by VibeLint from this sample's metrics. No source code or paths included.",
      "demo.outOf": "out of 100",
      "demo.gradeWord.A+": "Excellent",
      "demo.gradeWord.A": "Great",
      "demo.gradeWord.B": "Good",
      "demo.gradeWord.C": "Needs improvement",
      "demo.gradeWord.D": "Poor",
      "demo.gradeWord.F": "Critical",
      "demo.cat.dead": "Dead code",
      "demo.cat.duplicates": "Duplicates",
      "demo.cat.complexity": "Complexity",
      "demo.cat.deps": "Dependencies",
      "demo.filter.all": "All",
      "demo.findingsUnit": "findings",
      "demo.notScored": "n/a",
      "demo.inputFiles": "source files",
      "demo.inputLines": "logical lines",
      "demo.inputFunctions": "functions",
      "demo.inputDeps": "measurable deps",
      "demo.scoreLine": "score",
      "demo.location": "Location",
      "demo.message": "Analyzer message",
      "demo.evidence": "Evidence",
      "demo.nextCheck": "Next check",
      "demo.related": "Related locations",
      "demo.severity.high": "High",
      "demo.severity.medium": "Medium",
      "demo.severity.low": "Low",
      "demo.emptyFilter": "No findings in this category for this sample.",
      "demo.roastOff": "Turn on the switch to roast this report. Partial or empty scans are never mocked.",
      "demo.roastSeed0": "seed 0 · recorded CLI output",
      "demo.roastSeedN": "seed {n} · offline template engine",
      "demo.roastCat.dead": "Dead code",
      "demo.roastCat.duplicates": "Duplicates",
      "demo.roastCat.complexity": "Complexity",
      "demo.roastCat.unused_deps": "Unused dependencies",
      "demo.roastCat.cycles": "Dependency cycles",
      "demo.roastCat.low_score": "Low health score",
      "demo.roastCat.high_score": "High health score",
      "demo.roastCat.clean": "Clean report",
      "demo.roastCat.mixed": "Mixed findings",
      "demo.roastCat.partial": "Partial analysis",
      "demo.roastCat.insufficient": "Insufficient data",
      "demo.cardAlt": "VibeLint share card for {name}: health score {score} out of 100, grade {grade}",
      "demo.cardAltInsufficient": "VibeLint share card for {name}: insufficient data",
      "demo.dlCard": "Download card PNG",
      "demo.dlHtml": "Download HTML report",
      "demo.dlJson": "Download JSON report",
      "demo.healthLabel": "Health score",
      "demo.viewReport": "Open the full HTML report for this sample in a new tab",
      "features.title": "Built for the code that ships faster than it is reviewed",
      "features.lede": "VibeLint reads repository files as data. It never runs project scripts, macros, Cargo, npm or repository tools, and it never edits your source.",
      "features.f1Title": "A health score you can argue with",
      "features.f1Body": "Findings are weighted by severity and confidence, then normalized by logical lines, measured functions, clone-eligible bodies and dependency graphs. A large project is not punished for being large, an empty one is never scored 100, and a partial scan is marked provisional and capped at 94.",
      "features.f2Title": "Diff-aware, even in files you never touched",
      "features.f2Body": "Compare the working tree against any local Git revision without checking it out. Findings become introduced, existing, resolved or unknown. Remove the last import of an old file and VibeLint reports the dead module in the file that did not change.",
      "features.fDeadTitle": "Dead code that connects the dots",
      "features.fDeadBody": "Unreachable modules are reported as one connected chain with its root set. Unreferenced private functions are found only when no resolved reference exists in their scope, so callbacks and function values still count as uses.",
      "features.fDupTitle": "Structural duplicates and branch-heavy functions",
      "features.fDupBody": "Duplicate bodies are matched on a canonical token sequence, so renamed parameters and reformatting cannot hide them. Complexity is counted per function and reports only above your configured limit.",
      "features.fDepsTitle": "Cycles and dependencies nobody imports",
      "features.fDepsBody": "Runtime import cycles are reported with a real closed path. Unused direct dependencies in package.json are flagged only when the package's import evidence is complete, with tooling and script-launched packages excluded.",
      "features.fShareTitle": "Reports people actually open",
      "features.fShareBody": "A self-contained bilingual HTML report, 1200×630 and 1080×1080 PNG or SVG share cards with bundled fonts, and local SVG badges for your README. All generated offline, with no external requests. Optional AI review is separate and opt-in.",
      "features.fAutoTitle": "Fits your workflow",
      "features.fAutoBody": "A read-only local MCP server exposes scan and diff to coding agents. A composite GitHub Action gates pull requests on findings or a minimum health score. And when you need a laugh, Roast My Code comments on the report, offline. Optional AI review is opt-in, sends only the previewed payload, and never runs without confirmation.",
      "languages.title": "Eight languages. Honest coverage.",
      "languages.lede": "The parsers are compiled into the single executable, so none of these languages need to be installed. Rules differ by language family, and the report tells you when a claim is suppressed.",
      "languages.colFamily": "Family",
      "languages.colParser": "Parser",
      "languages.colCoverage": "What is covered",
      "languages.rust": "Module reachability, private free functions, structural clones and cyclomatic complexity. Rust mod containment is never treated as a runtime cycle.",
      "languages.js": "All six rules: reachability with tsconfig paths and barrels, unused non-exported functions, clones, complexity, runtime import cycles and unused direct package.json dependencies.",
      "languages.python": "Module reachability, private module functions, structural clones, complexity and runtime import cycles between analyzed modules.",
      "languages.go": "Package reachability from main and tests, unexported functions and methods, clones, complexity and package import cycles.",
      "languages.java": "Package reachability, private methods, clones, complexity and runtime package reference cycles. Reflective loading is guarded conservatively.",
      "languages.note": "Full per-rule matrix:",
      "install.title": "From zero to first report in one command",
      "install.lede": "Installers detect your OS and CPU, download the official binary, verify its SHA-256 checksum and never ask for administrator rights. They do not edit your shell files; they print the PATH line if you need it.",
      "install.tabWindows": "Windows",
      "install.tabLinux": "Linux",
      "install.tabMacos": "macOS",
      "install.tabCargo": "Cargo",
      "install.tabManual": "Manual download",
      "install.pending": "The one-line commands activate when the v0.3.0 tag and its release assets are published. Until then, build from source with the Cargo tab.",
      "install.details": "Platform matrix and uninstall instructions",
      "install.then": "Then run",
      "privacy.title": "Your code stays on your machine. Optional AI is opt-in.",
      "privacy.lede": "Offline analysis needs no account, server or model call. Optional AI review is separate: choose a level, inspect the exact payload, and confirm before anything goes to the VibeLint gateway and an external provider.",
      "privacy.p1Title": "Local analysis",
      "privacy.p1Body": "Parsing, rules, scoring, cards and dashboards all run inside the VibeLint process.",
      "privacy.p2Title": "No silent uploads, no telemetry",
      "privacy.p2Body": "Analysis makes no network requests. The website has no analytics or trackers. Network access happens only when you run --ai or confirm a dashboard AI send; see docs/ai.md for exactly what is shared.",
      "privacy.p3Title": "No API keys or accounts for users",
      "privacy.p3Body": "You never enter provider keys, URLs or models. The gateway operator configures the provider; offline use needs no signup or key.",
      "privacy.p4Title": "Read-only by design",
      "privacy.p4Body": "Repository scripts, build.rs, macros, Cargo and npm are never executed. Source files are never edited.",
      "privacy.p5Title": "Free and open source",
      "privacy.p5Body": "MIT licensed. Read it, audit it, fork it, or run the whole verification suite yourself.",
      "github.title": "Take it for a spin, or take it apart",
      "github.lede": "Everything lives in one public repository: source, roadmap, docs, fixtures and the accuracy benchmarks. Issues and pull requests are welcome.",
      "github.star": "Star on GitHub",
      "github.download": "Download latest release",
      "github.issue": "Report an issue",
      "github.contribute": "Contribute",
      "github.docs": "Documentation",
      "github.changelog": "Release history",
      "footer.tagline": "Your AI writes code. Who cleans up the mess?",
      "footer.license": "MIT License",
      "footer.history": "Release history",
      "footer.note": "Static page. No cookies, no analytics. Fonts served from this domain.",
    },
    fa: {
      "a11y.skip": "رفتن به محتوا",
      "nav.menu": "منو",
      "nav.features": "امکانات",
      "nav.demo": "نمایش زنده",
      "nav.install": "نصب",
      "nav.docs": "مستندات",
      "nav.theme": "تغییر تم رنگی",
      "hero.kicker": "بازبینی کد آفلاین · ابزار خط فرمان Rust",
      "hero.title": "هوش مصنوعی کد می‌نویسد.\nکی خرابکاری را جمع می‌کند؟",
      "hero.lede": "کد مرده، منطق تکراری، پیچیدگی بیش از حد و مشکلات وابستگی را قبل از رسیدن به تولید پیدا کنید.",
      "hero.ctaPrimary": "دریافت وایب‌لینت",
      "hero.ctaSecondary": "امتحان دمو",
      "hero.fact1": "به‌صورت پیش‌فرض آفلاین است. بدون حساب کاربری و تله‌متری. بررسی اختیاری AI فقط همان دادهٔ دقیقی را می‌فرستد که تأیید کنید.",
      "hero.fact2": "هشت زبان، شش قانون، مقایسه با گیت و یک امتیاز سلامت.",
      "hero.fact3": "مجوز MIT. یک فایل اجرایی. آفلاین به‌صورت پیش‌فرض.",
      "hero.terminalNote": "خروجی واقعی اجرای وایب‌لینت روی پروژه‌های نمونهٔ همراه مخزن. هیچ چیزی شبیه‌سازی نشده است.",
      "copy.label": "کپی",
      "copy.done": "کپی شد",
      "proof.title": "یک فایل HTML. همهٔ یافته‌ها، به زبان خودتان.",
      "proof.body": "هر گزارش یک فایل آفلاین مستقل است. امتیاز سلامت، تفکیک دسته‌ها، استودیوی کارت اشتراکی و دکمهٔ رست کد داخلش هست. بین انگلیسی و فارسی (راست‌به‌چپ) جابه‌جا شوید بدون از دست دادن فیلترها.",
      "proof.shotEn": "داشبورد انگلیسی روی نمونهٔ چندزبانه",
      "proof.shotFa": "همان گزارش، چیدمان فارسی راست‌به‌چپ",
      "demo.title": "داخل گزارش‌های واقعی را ببینید",
      "demo.lede": "پنج پروژهٔ نمونهٔ همراه مخزن که با خود موتور وایب‌لینت ۰٫۳٫۰ تحلیل شده‌اند. پروژه را عوض کنید، یافته‌ها را فیلتر کنید، رست را امتحان کنید و کارت اشتراکی واقعی را ببینید. هیچ چیزی آپلود نمی‌شود و مرورگر شما اسکن نمی‌کند.",
      "demo.sampleLabel": "تحلیل‌های نمونه · پروژه‌های همراه مخزن · بدون اسکن زنده",
      "demo.findingsTitle": "یافته‌ها",
      "demo.roastTitle": "رست کد",
      "demo.roastToggle": "فعال",
      "demo.roastHint": "آفلاین و قالبی، و فقط وقتی انتخاب می‌شود که با یافته‌های گزارش جور باشد.",
      "demo.roastAgain": "یکی دیگه",
      "demo.cardTitle": "کارت قابل اشتراک",
      "demo.cardLight": "روشن",
      "demo.cardDark": "تیره",
      "demo.cardHint": "ساختهٔ خود وایب‌لینت از شاخص‌های این نمونه. هیچ کد سورس یا مسیری داخلش نیست.",
      "demo.outOf": "از ۱۰۰",
      "demo.gradeWord.A+": "عالی",
      "demo.gradeWord.A": "خیلی خوب",
      "demo.gradeWord.B": "خوب",
      "demo.gradeWord.C": "نیاز به بهبود",
      "demo.gradeWord.D": "ضعیف",
      "demo.gradeWord.F": "بحرانی",
      "demo.cat.dead": "کد مرده",
      "demo.cat.duplicates": "کد تکراری",
      "demo.cat.complexity": "پیچیدگی",
      "demo.cat.deps": "وابستگی‌ها",
      "demo.filter.all": "همه",
      "demo.findingsUnit": "یافته",
      "demo.notScored": "نامشخص",
      "demo.inputFiles": "فایل سورس",
      "demo.inputLines": "خط منطقی",
      "demo.inputFunctions": "تابع",
      "demo.inputDeps": "وابستگی قابل اندازه‌گیری",
      "demo.scoreLine": "امتیاز",
      "demo.location": "محل",
      "demo.message": "پیام تحلیل‌گر",
      "demo.evidence": "شواهد",
      "demo.nextCheck": "بررسی بعدی",
      "demo.related": "محل‌های مرتبط",
      "demo.severity.high": "زیاد",
      "demo.severity.medium": "متوسط",
      "demo.severity.low": "کم",
      "demo.emptyFilter": "در این دسته برای این نمونه یافته‌ای نیست.",
      "demo.roastOff": "سوئیچ را روشن کنید تا این گزارش رست شود. اسکن ناقص یا خالی هیچ‌وقت مسخره نمی‌شود.",
      "demo.roastSeed0": "seed 0 · خروجی ضبط‌شدهٔ CLI",
      "demo.roastSeedN": "seed {n} · موتور قالب آفلاین",
      "demo.roastCat.dead": "کد مرده",
      "demo.roastCat.duplicates": "کد تکراری",
      "demo.roastCat.complexity": "پیچیدگی",
      "demo.roastCat.unused_deps": "وابستگی‌های بلااستفاده",
      "demo.roastCat.cycles": "چرخه‌های وابستگی",
      "demo.roastCat.low_score": "نمرهٔ پایین سلامت",
      "demo.roastCat.high_score": "نمرهٔ بالای سلامت",
      "demo.roastCat.clean": "گزارش تمیز",
      "demo.roastCat.mixed": "یافته‌های متنوع",
      "demo.roastCat.partial": "تحلیل ناقص",
      "demo.roastCat.insufficient": "دادهٔ ناکافی",
      "demo.cardAlt": "کارت اشتراکی وایب‌لینت برای {name}: امتیاز سلامت {score} از ۱۰۰، نمرهٔ {grade}",
      "demo.cardAltInsufficient": "کارت اشتراکی وایب‌لینت برای {name}: دادهٔ ناکافی",
      "demo.dlCard": "دانلود کارت PNG",
      "demo.dlHtml": "دانلود گزارش HTML",
      "demo.dlJson": "دانلود گزارش JSON",
      "demo.healthLabel": "امتیاز سلامت",
      "demo.viewReport": "باز کردن گزارش کامل HTML این نمونه در زبانهٔ جدید",
      "features.title": "ساخته‌شده برای کدی که سریع‌تر از بازبینی منتشر می‌شود",
      "features.lede": "وایب‌لینت فایل‌های مخزن را فقط به‌عنوان داده می‌خواند. هیچ اسکریپت پروژه، ماکرو، Cargo، npm یا ابزار مخزن را اجرا نمی‌کند و سورس شما را تغییر نمی‌دهد.",
      "features.f1Title": "امتیاز سلامتی که می‌شود درباره‌اش بحث کرد",
      "features.f1Body": "یافته‌ها بر اساس شدت و اطمینان وزن می‌گیرند و بعد نسبت به خطوط منطقی، توابع اندازه‌گیری‌شده، بدنه‌های واجد شرایط تکرار و گراف وابستگی‌ها نرمال می‌شوند. پروژهٔ بزرگ فقط به خاطر بزرگی جریمه نمی‌شود، پروژهٔ خالی هیچ‌وقت ۱۰۰ نمی‌گیرد و اسکن ناقص «موقت» علامت می‌خورد و حداکثر ۹۴ می‌شود.",
      "features.f2Title": "مقایسه با گیت، حتی در فایل‌هایی که دست نزده‌اید",
      "features.f2Body": "درخت کاری را با هر مرجع محلی گیت مقایسه کنید بدون این‌که آن را checkout کنید. یافته‌ها به جدید، قبلی، رفع‌شده و نامشخص تقسیم می‌شوند. آخرین import یک فایل قدیمی را حذف کنید تا وایب‌لینت ماژول مرده را در همان فایلی که تغییری نکرده گزارش کند.",
      "features.fDeadTitle": "کد مرده‌ای که نخ را پیدا می‌کند",
      "features.fDeadBody": "ماژول‌های خارج از دسترس به‌صورت یک زنجیرهٔ متصل همراه با ریشه‌ها گزارش می‌شوند. تابع خصوصی بدون ارجاع فقط وقتی پیدا می‌شود که هیچ ارجاع حل‌شده‌ای در محدوده‌اش نباشد؛ پس callback و مقدار تابع هم استفاده حساب می‌شوند.",
      "features.fDupTitle": "کد تکراری ساختاری و توابع پرشاخه",
      "features.fDupBody": "بدنه‌های تکراری روی دنبالهٔ توکنی استانداردشده مقایسه می‌شوند، پس تغییر نام پارامتر یا فرمت‌بندی نمی‌تواند پنهانشان کند. پیچیدگی برای هر تابع جداگانه شمرده می‌شود و فقط بالاتر از حد تنظیم‌شده گزارش می‌شود.",
      "features.fDepsTitle": "چرخه‌ها و وابستگی‌هایی که کسی import نمی‌کند",
      "features.fDepsBody": "چرخه‌های import زمان اجرا با یک مسیر بستهٔ واقعی گزارش می‌شوند. وابستگی‌های مستقیم بلااستفاده در package.json فقط وقتی علامت می‌خورند که شواهد import آن پکیج کامل باشد؛ پکیج‌های ابزاری و پکیج‌هایی که اسکریپت‌ها اجرا می‌کنند کنار گذاشته می‌شوند.",
      "features.fShareTitle": "گزارش‌هایی که واقعاً باز می‌شوند",
      "features.fShareBody": "گزارش HTML دوزبانهٔ خودبسنده، کارت‌های اشتراکی ۱۲۰۰×۶۳۰ و ۱۰۸۰×۱۰۸۰ به‌صورت PNG یا SVG با فونت‌های همراه، و بج‌های SVG محلی برای README. همه آفلاین و بدون هیچ درخواست خارجی ساخته می‌شوند. بررسی اختیاری AI جداگانه و با تأیید صریح انجام می‌شود.",
      "features.fAutoTitle": "با گردش کار شما هماهنگ است",
      "features.fAutoBody": "سرور محلی و فقط‌خواندنی MCP اسکن و مقایسه را در اختیار دستیارهای کدنویسی می‌گذارد. اکشن مرکب گیت‌هاب پول‌ریکوئست‌ها را بر اساس یافته‌ها یا حداقل امتیاز سلامت کنترل می‌کند. و وقتی خنده لازم دارید، رست کد آفلاین دربارهٔ گزارش شوخی می‌کند. بررسی اختیاری AI فقط پس از تأیید و با همان دادهٔ پیش‌نمایش‌شده انجام می‌شود.",
      "languages.title": "هشت زبان. پوشش صادقانه.",
      "languages.lede": "پارسرها داخل همان یک فایل اجرایی کامپایل شده‌اند، پس لازم نیست هیچ‌کدام از این زبان‌ها نصب باشند. قوانین در هر خانوادهٔ زبانی فرق می‌کنند و گزارش به شما می‌گوید کِی یک ادعا سرکوب شده است.",
      "languages.colFamily": "خانواده",
      "languages.colParser": "پارسر",
      "languages.colCoverage": "چه چیزی پوشش داده می‌شود",
      "languages.rust": "دسترسی‌پذیری ماژول، توابع آزاد خصوصی، کد تکراری ساختاری و پیچیدگی حلقه‌ای. ساختار mod در Rust هیچ‌وقت چرخهٔ زمان اجرا حساب نمی‌شود.",
      "languages.js": "هر شش قانون: دسترسی‌پذیری با مسیرهای tsconfig و barrel، توابع غیرخارجی بدون استفاده، کد تکراری، پیچیدگی، چرخهٔ import زمان اجرا و وابستگی‌های مستقیم بلااستفادهٔ package.json.",
      "languages.python": "دسترسی‌پذیری ماژول، توابع خصوصی ماژول، کد تکراری ساختاری، پیچیدگی و چرخه‌های import زمان اجرا بین ماژول‌های تحلیل‌شده.",
      "languages.go": "دسترسی‌پذیری پکیج از main و تست‌ها، توابع و متدهای exportنشده، کد تکراری، پیچیدگی و چرخه‌های import بین پکیج‌ها.",
      "languages.java": "دسترسی‌پذیری پکیج، متدهای خصوصی، کد تکراری، پیچیدگی و چرخه‌های ارجاع زمان اجرا بین پکیج‌ها. بارگذاری بازتابی محتاطانه محافظت می‌شود.",
      "languages.note": "ماتریس کامل هر قانون:",
      "install.title": "از صفر تا اولین گزارش با یک دستور",
      "install.lede": "نصب‌کننده سیستم‌عامل و پردازنده را تشخیص می‌دهد، فایل اجرایی رسمی را می‌گیرد، هش SHA-256 را بررسی می‌کند و هیچ‌وقت درخواست دسترسی مدیر نمی‌کند. فایل‌های شل شما را تغییر نمی‌دهد و اگر لازم باشد خط PATH را چاپ می‌کند.",
      "install.tabWindows": "ویندوز",
      "install.tabLinux": "لینوکس",
      "install.tabMacos": "مک",
      "install.tabCargo": "Cargo",
      "install.tabManual": "دانلود دستی",
      "install.pending": "دستورهای تک‌خطی وقتی فعال می‌شوند که تگ v0.3.0 و فایل‌های انتشارش منتشر شده باشند. تا آن موقع از تب Cargo از سورس بسازید.",
      "install.details": "ماتریس پلتفرم‌ها و راهنمای حذف نصب",
      "install.then": "بعد اجرا کنید",
      "privacy.title": "کد شما روی دستگاه خودتان می‌ماند. هوش مصنوعی اختیاری است.",
      "privacy.lede": "تحلیل آفلاین به حساب، سرور یا فراخوانی مدل نیاز ندارد. بررسی اختیاری AI جداست: سطح را انتخاب می‌کنید، بدنهٔ دقیق را می‌بینید و پیش از ارسال به دروازهٔ وایب‌لینت و سرویس خارجی تأیید می‌کنید.",
      "privacy.p1Title": "تحلیل محلی",
      "privacy.p1Body": "پارس، قوانین، امتیازدهی، کارت‌ها و داشبوردها همه داخل پروسهٔ وایب‌لینت اجرا می‌شوند.",
      "privacy.p2Title": "بدون آپلود پنهانی، بدون تله‌متری",
      "privacy.p2Body": "تحلیل هیچ درخواست شبکه‌ای نمی‌فرستد و این وب‌سایت ابزار تحلیلی یا ردیاب ندارد. دسترسی شبکه فقط وقتی رخ می‌دهد که --ai را اجرا کنید یا ارسال AI را در داشبورد تأیید کنید؛ جزئیات دقیق در docs/ai.md آمده است.",
      "privacy.p3Title": "بدون کلید API یا حساب برای کاربر",
      "privacy.p3Body": "کاربر هرگز کلید، آدرس یا نام مدل را وارد نمی‌کند. گردانندهٔ دروازه سرویس‌دهنده را تنظیم می‌کند و استفادهٔ آفلاین به ثبت‌نام یا کلید نیاز ندارد.",
      "privacy.p4Title": "فقط‌خواندنی به‌صورت طراحی‌شده",
      "privacy.p4Body": "اسکریپت‌های مخزن، build.rs، ماکروها، Cargo و npm هیچ‌وقت اجرا نمی‌شوند. فایل‌های سورس هیچ‌وقت ویرایش نمی‌شوند.",
      "privacy.p5Title": "رایگان و متن‌باز",
      "privacy.p5Body": "مجوز MIT. بخوانیدش، ممیزی کنید، fork کنید یا کل مجموعهٔ تست را خودتان اجرا کنید.",
      "github.title": "امتحانش کنید، یا بازش کنید",
      "github.lede": "همه‌چیز در یک مخزن عمومی است: سورس، نقشهٔ راه، مستندات، پروژه‌های نمونه و بنچمارک دقت. ایشو و پول‌ریکوئست خوش‌آمد است.",
      "github.star": "ستاره در گیت‌هاب",
      "github.download": "دانلود آخرین نسخه",
      "github.issue": "گزارش مشکل",
      "github.contribute": "مشارکت",
      "github.docs": "مستندات",
      "github.changelog": "تاریخچهٔ انتشار",
      "footer.tagline": "هوش مصنوعی کد می‌نویسد. کی خرابکاری را جمع می‌کند؟",
      "footer.license": "مجوز MIT",
      "footer.history": "تاریخچهٔ انتشار",
      "footer.note": "صفحهٔ ایستا. بدون کوکی و ابزار تحلیلی. فونت‌ها از همین دامنه سرو می‌شوند.",
    },
  };
  const installData = {
    en: {
      windows: {
        command: "irm https://raw.githubusercontent.com/zyron-orion/VibeLint/v0.3.0/install.ps1 | iex",
        note: "Works in Windows PowerShell 5.1 and PowerShell 7. Detects x64 (ARM64 is experimental), verifies SHA-256, installs to %LOCALAPPDATA%\\Programs\\VibeLint and prints the PATH line. Prefer to inspect first? Download install.ps1, read it, then run it with -Version v0.3.0.",
      },
      linux: {
        command: "curl -fsSL https://raw.githubusercontent.com/zyron-orion/VibeLint/v0.3.0/install.sh | sh",
        note: "Detects Linux x86_64 and arm64, verifies SHA-256, installs to ~/.local/bin and never uses sudo. Choose another directory with sh -s -- --dir DIR, or inspect the script before running it.",
      },
      macos: {
        command: "curl -fsSL https://raw.githubusercontent.com/zyron-orion/VibeLint/v0.3.0/install.sh | sh",
        note: "Detects Apple Silicon (ARM64) and Intel (x86_64), verifies SHA-256 and installs to ~/.local/bin without touching your shell configuration.",
      },
      cargo: {
        command: "cargo install --git https://github.com/zyron-orion/VibeLint --rev a72ecfc7f12298160fe2577df0de8941d09ed116 --locked",
        note: "Needs stable Rust 1.97 or newer and a C compiler for the bundled grammars. Building a local checkout instead: cargo install --path . --locked",
      },
      manual: {
        command: "# Pick the asset for your platform from the release page, then verify it\ncurl -fLO https://github.com/zyron-orion/VibeLint/releases/latest/download/vibelint-Linux-X64\ncurl -fLO https://github.com/zyron-orion/VibeLint/releases/latest/download/SHA256SUMS\nsha256sum -c --ignore-missing SHA256SUMS\nchmod +x vibelint-Linux-X64 && mv vibelint-Linux-X64 vibelint\n./vibelint --version",
        note: "Assets: vibelint-Windows-X64.exe, vibelint-Windows-ARM64.exe (experimental), vibelint-Linux-X64, vibelint-Linux-X64-MUSL, vibelint-Linux-ARM64-MUSL, vibelint-macOS-ARM64, vibelint-macOS-X64. Every release ships SHA256SUMS; verify before running.",
      },
    },
    fa: {
      windows: {
        command: "irm https://raw.githubusercontent.com/zyron-orion/VibeLint/v0.3.0/install.ps1 | iex",
        note: "در Windows PowerShell 5.1 و PowerShell 7 کار می‌کند. معماری x64 را تشخیص می‌دهد (ARM64 آزمایشی است)، هش SHA-256 را بررسی می‌کند، در %LOCALAPPDATA%\\Programs\\VibeLint نصب می‌کند و خط PATH را چاپ می‌کند. می‌خواهید اول ببینید؟ فایل install.ps1 را دانلود و مطالعه کنید و با ‎-Version v0.3.0 اجرا کنید.",
      },
      linux: {
        command: "curl -fsSL https://raw.githubusercontent.com/zyron-orion/VibeLint/v0.3.0/install.sh | sh",
        note: "لینوکس x86_64 و arm64 را تشخیص می‌دهد، هش SHA-256 را بررسی می‌کند، در ~/.local/bin نصب می‌کند و هیچ‌وقت sudo نمی‌خواهد. با sh -s -- --dir DIR پوشهٔ دیگری بدهید یا اول اسکریپت را بررسی کنید.",
      },
      macos: {
        command: "curl -fsSL https://raw.githubusercontent.com/zyron-orion/VibeLint/v0.3.0/install.sh | sh",
        note: "اپل سیلیکون (ARM64) و اینتل (x86_64) را تشخیص می‌دهد، هش SHA-256 را بررسی می‌کند و بدون دست زدن به تنظیمات شل در ~/.local/bin نصب می‌کند.",
      },
      cargo: {
        command: "cargo install --git https://github.com/zyron-orion/VibeLint --rev a72ecfc7f12298160fe2577df0de8941d09ed116 --locked",
        note: "به Rust پایدار ۱٫۹۷ یا جدیدتر و یک کامپایلر C برای گرامرهای همراه نیاز دارد. برای ساخت از کپی محلی: cargo install --path . --locked",
      },
      manual: {
        command: "# فایل مناسب پلتفرم خود را از صفحهٔ انتشار بردارید و بررسی کنید\ncurl -fLO https://github.com/zyron-orion/VibeLint/releases/latest/download/vibelint-Linux-X64\ncurl -fLO https://github.com/zyron-orion/VibeLint/releases/latest/download/SHA256SUMS\nsha256sum -c --ignore-missing SHA256SUMS\nchmod +x vibelint-Linux-X64 && mv vibelint-Linux-X64 vibelint\n./vibelint --version",
        note: "فایل‌ها: vibelint-Windows-X64.exe، vibelint-Windows-ARM64.exe (آزمایشی)، vibelint-Linux-X64، vibelint-Linux-X64-MUSL، vibelint-Linux-ARM64-MUSL، vibelint-macOS-ARM64، vibelint-macOS-X64. هر انتشار SHA256SUMS دارد؛ قبل از اجرا بررسی کنید.",
      },
    },
  };
  const T = (key) => {
    const value = dict[lang] && dict[lang][key];
    if (value != null) return value;
    if (dict.en[key] != null) return dict.en[key];
    return key;
  };

  let lang = "en";
  try {
    const saved = localStorage.getItem("vibelint-site-lang");
    if (saved === "fa" || saved === "en") lang = saved;
  } catch {}
  let theme = "light";
  try {
    const savedTheme = localStorage.getItem("vibelint-site-theme");
    if (savedTheme === "dark" || savedTheme === "light") theme = savedTheme;
  } catch {}

  function applyTheme() {
    document.documentElement.setAttribute("data-theme", theme);
    const btn = $("#theme-toggle");
    if (btn) {
      btn.setAttribute("aria-pressed", String(theme === "dark"));
      btn.setAttribute("aria-label", theme === "dark" ? "Switch to light theme" : "Switch to dark theme");
    }
    const meta = $('meta[name="theme-color"]');
    if (meta) meta.setAttribute("content", theme === "dark" ? "#1b1411" : "#FFF8EF");
  }

  // ---------- Copy helper ----------
  async function copyText(text) {
    try {
      if (navigator.clipboard && navigator.clipboard.writeText) {
        await navigator.clipboard.writeText(text);
        return true;
      }
    } catch {}
    try {
      const ta = document.createElement("textarea");
      ta.value = text;
      ta.setAttribute("readonly", "");
      ta.style.position = "fixed";
      ta.style.opacity = "0";
      document.body.append(ta);
      ta.select();
      const ok = document.execCommand("copy");
      ta.remove();
      return ok;
    } catch {
      return false;
    }
  }
  function bindCopy(button, getText) {
    let timer = null;
    button.addEventListener("click", async () => {
      const ok = await copyText(getText());
      const label = button.querySelector("span") || button;
      label.textContent = ok ? T("copy.done") : T("copy.label");
      button.classList.toggle("copied", ok);
      clearTimeout(timer);
      timer = setTimeout(() => {
        label.textContent = T("copy.label");
        button.classList.remove("copied");
      }, 1600);
    });
  }

  // ---------- Hero terminal ----------
  const heroOrder = ["scan", "roastFa", "diff"];
  let heroTab = "scan";
  function renderHero() {
    const hero = DATA && DATA.hero ? DATA.hero[heroTab] : null;
    if (!hero) return;
    $("#terminal-command").textContent = hero.command;
    $("#terminal-output").textContent = hero.output;
    const panel = $("#terminal-output");
    panel.setAttribute("aria-labelledby", "tab-" + (heroTab === "roastFa" ? "roast" : heroTab));
    $$("#hero-terminal [data-hero-tab]").forEach((btn) => {
      btn.setAttribute("aria-selected", String(btn.dataset.heroTab === heroTab));
      btn.tabIndex = btn.dataset.heroTab === heroTab ? 0 : -1;
    });
  }
  function initHero() {
    $$("#hero-terminal [data-hero-tab]").forEach((btn) => {
      btn.addEventListener("click", () => {
        heroTab = btn.dataset.heroTab;
        renderHero();
      });
      btn.addEventListener("keydown", (e) => {
        if (e.key !== "ArrowRight" && e.key !== "ArrowLeft") return;
        e.preventDefault();
        const dir = e.key === "ArrowRight" ? 1 : -1;
        const idx = heroOrder.indexOf(heroTab);
        heroTab = heroOrder[(idx + dir + heroOrder.length) % heroOrder.length];
        renderHero();
        const active = $('#hero-terminal [data-hero-tab="' + heroTab + '"]');
        if (active) active.focus();
      });
    });
    bindCopy($("#terminal-copy"), () => ($("#terminal-command").textContent || ""));
    renderHero();
  }

  // ---------- Install tabs ----------
  const installOrder = ["windows", "linux", "macos", "cargo", "manual"];
  let installTab = "windows";
  function renderInstall() {
    const data = installData[lang][installTab] || installData.en[installTab];
    $("#install-command").textContent = data.command;
    $("#install-note").textContent = data.note;
    const tabId = "itab-" + installTab;
    $("#install-panel").setAttribute("aria-labelledby", tabId);
    $$(".install-tabs [data-install-tab]").forEach((btn) => {
      const on = btn.dataset.installTab === installTab;
      btn.setAttribute("aria-selected", String(on));
      btn.tabIndex = on ? 0 : -1;
    });
  }
  function initInstall() {
    $$(".install-tabs [data-install-tab]").forEach((btn) => {
      btn.addEventListener("click", () => {
        installTab = btn.dataset.installTab;
        renderInstall();
      });
      btn.addEventListener("keydown", (e) => {
        if (e.key !== "ArrowRight" && e.key !== "ArrowLeft") return;
        e.preventDefault();
        const dir = (e.key === "ArrowRight") !== (lang === "fa") ? 1 : -1;
        const idx = installOrder.indexOf(installTab);
        installTab = installOrder[(idx + dir + installOrder.length) % installOrder.length];
        renderInstall();
        const active = $('.install-tabs [data-install-tab="' + installTab + '"]');
        if (active) active.focus();
      });
    });
    bindCopy($("#install-copy"), () => ($("#install-command").textContent || ""));
    renderInstall();
  }

  // ---------- Demo ----------
  const demo = {
    project: "polyglot",
    filter: "all",
    roastOn: false,
    roastSeed: 0,
    cardTheme: "light",
    expanded: new Set(),
  };
  function currentProject() {
    return DATA.projects.find((p) => p.id === demo.project) || DATA.projects[0];
  }
  function liveFindings(report) {
    return report.findings.filter((f) => f.status !== "resolved" && f.status !== "unknown");
  }
  const FA_FINDING_TEXT = {
    DEAD001: (f, symbol) => "از نقطه‌های ورود، مسیری به " + (symbol || "این ماژول") + " پیدا نشد.",
    DEAD002: (f, symbol) => "برای " + (symbol || "این تابع") + " ارجاعی در محدودهٔ بررسی پیدا نشد.",
    DEP001: () => "بین بخش‌های پروژه چرخهٔ وابستگی وجود دارد.",
    DEP002: (f, symbol) => "استفاده‌ای از وابستگی " + symbol + " پیدا نشد.",
    DUP001: (f) => "ساختار این کد در " + (1 + f.related_locations.length) + " محل مشابه است.",
    CPLX001: (f, symbol) => "پیچیدگی تابع " + symbol + " از حد تعیین‌شده بیشتر است.",
  };
  function describeFinding(f) {
    if (lang !== "fa") return f.message;
    const build = FA_FINDING_TEXT[f.rule_id];
    if (!build) return f.message;
    const names = Array.from(f.message.matchAll(/`([^`]+)`/g), (m) => m[1]);
    const symbol = names[0] ? "\u2066" + names[0] + "\u2069" : "";
    return build(f, symbol);
  }
  // Mirrors src/roast.rs so "Another roast" is reproducible and offline.
  function fnv1a32(str) {
    let h = 0x811c9dc5;
    for (let i = 0; i < str.length; i++) {
      h ^= str.charCodeAt(i) & 0xff;
      h = Math.imul(h, 0x01000193) >>> 0;
    }
    return h >>> 0;
  }
  function liveRuleCount(report, rule) {
    return report.findings.filter((f) => f.rule_id === rule && f.status !== "resolved" && f.status !== "unknown").length;
  }
  function roastCounts(report) {
    return {
      dead: liveRuleCount(report, "DEAD001") + liveRuleCount(report, "DEAD002"),
      duplicates: liveRuleCount(report, "DUP001"),
      complexity: liveRuleCount(report, "CPLX001"),
      unused: liveRuleCount(report, "DEP002"),
      cycles: liveRuleCount(report, "DEP001"),
    };
  }
  function roastDominantCategory(counts, total, score) {
    const pairs = [
      ["dead", counts.dead],
      ["duplicates", counts.duplicates],
      ["complexity", counts.complexity],
      ["cycles", counts.cycles],
      ["unused_deps", counts.unused],
    ];
    const max = Math.max(...pairs.map((x) => x[1]));
    const top = pairs.filter((x) => x[1] === max && max > 0).map((x) => x[0]);
    if (top.length === 1 && max * 100 >= total * 40) return top[0];
    if (score != null && score >= 90) return "high_score";
    return "mixed";
  }
  function roastContentCategory(counts, total, score) {
    if (total === 0) return "clean";
    if (score != null && score < 60) return "low_score";
    return roastDominantCategory(counts, total, score);
  }
  function roastCategory(report, counts, score) {
    if (report.coverage.failed > 0 || report.summary.unknown > 0) return "partial";
    if (report.health && report.health.status === "insufficient") return "insufficient";
    const total = counts.dead + counts.duplicates + counts.complexity + counts.unused + counts.cycles;
    return roastContentCategory(counts, total, score);
  }
  function makeRoast(report, roastLang, seed) {
    const counts = roastCounts(report);
    const health = report.health || {};
    const score = health.status !== "insufficient" ? health.score : null;
    const sourceFiles = health.inputs ? health.inputs.source_files : report.coverage.analyzed;
    const fp = `d${counts.dead}-u${counts.duplicates}-c${counts.complexity}-y${counts.cycles}-p${counts.unused}-s${score == null ? "x" : score}-f${sourceFiles}`;
    const category = roastCategory(report, counts, score);
    const list = (DATA.roastCatalog[roastLang] && DATA.roastCatalog[roastLang][category]) || [];
    const key = `${category}|${roastLang}|${seed}|${fp}`;
    const idx = list.length ? fnv1a32(key) % list.length : 0;
    return { category, message: list[idx] || "", index: idx };
  }
  function dialSvg(score) {
    const ns = "http://www.w3.org/2000/svg";
    const svg = document.createElementNS(ns, "svg");
    svg.setAttribute("viewBox", "0 0 160 160");
    svg.setAttribute("aria-hidden", "true");
    const r = 62;
    const circ = 2 * Math.PI * r;
    const track = document.createElementNS(ns, "circle");
    track.setAttribute("class", "dial-track");
    track.setAttribute("cx", "80");
    track.setAttribute("cy", "80");
    track.setAttribute("r", String(r));
    svg.append(track);
    if (score != null) {
      const frac = Math.max(0, Math.min(1, score / 100));
      if (frac > 0.002) {
        const arc = document.createElementNS(ns, "circle");
        arc.setAttribute("class", "dial-arc");
        arc.setAttribute("cx", "80");
        arc.setAttribute("cy", "80");
        arc.setAttribute("r", String(r));
        if (frac < 0.999) {
          arc.setAttribute("stroke-dasharray", `${circ * frac} ${circ}`);
          arc.setAttribute("transform", "rotate(-90 80 80)");
        }
        svg.append(arc);
      }
    }
    return svg;
  }
  function renderProjectTabs() {
    const box = $("#project-tabs");
    box.replaceChildren();
    DATA.projects.forEach((p) => {
      const h = p.report.health;
      const btn = el("button");
      btn.type = "button";
      btn.setAttribute("role", "tab");
      btn.setAttribute("aria-selected", String(p.id === demo.project));
      btn.tabIndex = p.id === demo.project ? 0 : -1;
      btn.append(el("b", "", p.name[lang] || p.name.en));
      btn.append(el("small", "", `health ${h.score}/100 · ${h.grade}`));
      btn.addEventListener("click", () => selectProject(p.id));
      btn.addEventListener("keydown", (e) => {
        if (e.key !== "ArrowRight" && e.key !== "ArrowLeft") return;
        e.preventDefault();
        const dir = (e.key === "ArrowRight") !== (lang === "fa") ? 1 : -1;
        const idx = DATA.projects.findIndex((x) => x.id === demo.project);
        const next = DATA.projects[(idx + dir + DATA.projects.length) % DATA.projects.length];
        selectProject(next.id);
        const active = $('#project-tabs [role="tab"][aria-selected="true"]');
        if (active) active.focus();
      });
      box.append(btn);
    });
  }
  function selectProject(id) {
    if (id === demo.project) return;
    demo.project = id;
    demo.filter = "all";
    demo.roastSeed = 0;
    demo.expanded = new Set();
    const ws = $("#demo-workspace");
    if (ws) {
      ws.classList.remove("is-swapping");
      void ws.offsetWidth;
      ws.classList.add("is-swapping");
    }
    renderDemo();
  }
  function renderSummary(project) {
    const report = project.report;
    const h = report.health;
    const box = $("#demo-summary");
    box.replaceChildren();
    const meta = el("div", "demo-meta");
    const titleWrap = el("div");
    titleWrap.append(el("h3", "", project.name[lang] || project.name.en));
    titleWrap.append(el("p", "", project.desc[lang] || project.desc.en));
    meta.append(titleWrap);
    const langs = el("div", "languages-line");
    Object.keys(h.inputs.languages || {})
      .sort()
      .forEach((name) => langs.append(el("span", "lang-pill", name)));
    meta.append(langs);
    box.append(meta);

    const layout = el("div", "score-layout");
    const dial = el("div", "score-dial");
    dial.append(dialSvg(h.score));
    const center = el("div", "dial-center");
    center.append(el("strong", "", String(h.score)));
    center.append(el("span", "", T("demo.outOf")));
    dial.append(center);
    layout.append(dial);

    const readout = el("div", "score-readout");
    readout.append(el("span", "grade-plate", h.grade));
    const rt = el("div");
    rt.append(el("b", "", T("demo.gradeWord." + h.grade)));
    rt.append(el("p", "", `${T("demo.healthLabel")} · ${h.score}/100 · health-v${h.algorithm_version}`));
    readout.append(rt);
    layout.append(readout);
    box.append(layout);

    const cats = el("div", "demo-cats");
    const live = liveFindings(report);
    h.categories.forEach((cat) => {
      const c = el("div", "demo-cat");
      const top = el("div", "demo-cat-top");
      top.append(el("span", "", T("demo.cat." + cat.category)));
      top.append(el("span", "", cat.score == null ? T("demo.notScored") : `${cat.score}/100`));
      c.append(top);
      const bar = el("div", "demo-bar");
      const fill = el("i");
      fill.style.width = (cat.score == null ? 0 : cat.score) + "%";
      bar.append(fill);
      c.append(bar);
      const count = live.filter((f) => f.category === cat.category).length;
      c.append(el("small", "", `${count} ${T("demo.findingsUnit")}`));
      cats.append(c);
    });
    box.append(cats);

    const inputs = el("div", "demo-inputs");
    [
      [T("demo.inputFiles"), h.inputs.source_files],
      [T("demo.inputLines"), h.inputs.logical_lines],
      [T("demo.inputFunctions"), h.inputs.functions],
      [T("demo.inputDeps"), h.inputs.measurable_dependencies],
    ].forEach(([label, value]) => {
      const item = el("span");
      item.append(label + " ");
      item.append(el("b", "", String(value)));
      inputs.append(item);
    });
    box.append(inputs);
  }
  function renderFilters(project) {
    const box = $("#finding-filters");
    box.replaceChildren();
    const live = liveFindings(project.report);
    const cats = ["all", "dead", "duplicates", "complexity", "deps"];
    cats.forEach((cat) => {
      const n = cat === "all" ? live.length : live.filter((f) => f.category === cat).length;
      const btn = el("button", "", `${cat === "all" ? T("demo.filter.all") : T("demo.cat." + cat)} (${n})`);
      btn.type = "button";
      btn.setAttribute("aria-pressed", String(demo.filter === cat));
      btn.addEventListener("click", () => {
        demo.filter = cat;
        renderFilters(project);
        renderFindings(project);
      });
      box.append(btn);
    });
  }
  function renderFindings(project) {
    const box = $("#finding-list");
    box.replaceChildren();
    const live = liveFindings(project.report).filter(
      (f) => demo.filter === "all" || f.category === demo.filter,
    );
    if (!live.length) {
      box.append(el("p", "empty-note", T("demo.emptyFilter")));
      return;
    }
    live.forEach((f) => {
      const id = project.id + ":" + f.id;
      const details = el("details", "finding");
      details.open = demo.expanded.has(id);
      details.addEventListener("toggle", () => {
        if (details.open) demo.expanded.add(id);
        else demo.expanded.delete(id);
      });
      const summary = el("summary");
      summary.append(el("span", "sev " + f.severity, T("demo.severity." + f.severity)));
      summary.append(el("span", "rule", f.rule_id));
      summary.append(el("span", "f-msg", describeFinding(f)));
      const chev = document.createElementNS("http://www.w3.org/2000/svg", "svg");
      chev.setAttribute("viewBox", "0 0 24 24");
      chev.setAttribute("class", "chev");
      chev.setAttribute("aria-hidden", "true");
      const path = document.createElementNS("http://www.w3.org/2000/svg", "path");
      path.setAttribute("d", "M6 9l6 6 6-6");
      path.setAttribute("fill", "none");
      path.setAttribute("stroke", "currentColor");
      path.setAttribute("stroke-width", "2");
      path.setAttribute("stroke-linecap", "round");
      path.setAttribute("stroke-linejoin", "round");
      chev.append(path);
      summary.append(chev);
      details.append(summary);

      const body = el("div", "finding-body");
      const loc = el("span", "loc", `${f.location.path}:${f.location.line}:${f.location.column}`);
      body.append(el("div", "muted small", T("demo.location") + ": "));
      body.append(loc);
      const msgP = el("p");
      msgP.append(el("b", "", T("demo.message") + ": "));
      msgP.append(document.createTextNode(f.message));
      body.append(msgP);
      if (f.related_locations && f.related_locations.length) {
        const rel = el("p");
        rel.append(el("b", "", T("demo.related") + ": "));
        rel.append(document.createTextNode(f.related_locations.map((l) => `${l.path}:${l.line}`).join(" · ")));
        body.append(rel);
      }
      const next = el("p", "next");
      next.append(el("b", "", T("demo.nextCheck") + ": "));
      next.append(document.createTextNode(f.suggestion));
      body.append(next);
      details.append(body);
      box.append(details);
    });
  }
  function renderRoast(project) {
    const toggle = $("#demo-roast-toggle");
    const out = $("#demo-roast-out");
    const again = $("#demo-roast-again");
    toggle.checked = demo.roastOn;
    out.replaceChildren();
    again.hidden = !demo.roastOn;
    if (!demo.roastOn) {
      out.append(el("p", "muted small", T("demo.roastOff")));
      return;
    }
    let roast;
    let tag;
    if (demo.roastSeed === 0) {
      roast = lang === "fa" ? project.roastFa : project.report.roast;
      tag = T("demo.roastSeed0");
    } else {
      roast = makeRoast(project.report, lang === "fa" ? "fa" : "en", demo.roastSeed);
      tag = T("demo.roastSeedN").replace("{n}", String(demo.roastSeed));
    }
    out.append(el("span", "roast-cat", T("demo.roastCat." + roast.category)));
    const quote = el("blockquote", "roast-quote", roast.message);
    quote.setAttribute("dir", lang === "fa" ? "rtl" : "ltr");
    out.append(quote);
    out.append(el("div", "roast-tag", tag));
  }
  function renderCard(project) {
    const img = $("#demo-card-img");
    const key = lang + "-" + demo.cardTheme;
    const src = project.cards[key] || project.cards["en-light"];
    img.src = src;
    img.width = 1200;
    img.height = 630;
    const h = project.report.health;
    const name = project.name[lang] || project.name.en;
    img.alt =
      h.score == null
        ? T("demo.cardAltInsufficient").replace("{name}", name)
        : T("demo.cardAlt").replace("{name}", name).replace("{score}", String(h.score)).replace("{grade}", h.grade);
    $$("[data-card-theme]").forEach((btn) => {
      btn.setAttribute("aria-pressed", String(btn.dataset.cardTheme === demo.cardTheme));
    });
    const dl = $("#demo-downloads");
    dl.replaceChildren();
    const cardLink = el("a", "primary-link", T("demo.dlCard"));
    cardLink.href = src;
    cardLink.setAttribute("download", "");
    const htmlLink = el("a", "", T("demo.dlHtml"));
    htmlLink.href = project.reportHtml;
    htmlLink.target = "_blank";
    htmlLink.rel = "noopener";
    htmlLink.title = T("demo.viewReport");
    const jsonLink = el("a", "", T("demo.dlJson"));
    jsonLink.href = project.reportJson;
    jsonLink.setAttribute("download", "");
    dl.append(cardLink, htmlLink, jsonLink);
  }
  function renderDemo() {
    if (!DATA || !DATA.projects) return;
    const project = currentProject();
    renderProjectTabs();
    renderSummary(project);
    renderFilters(project);
    renderFindings(project);
    renderRoast(project);
    renderCard(project);
  }
  function initDemo() {
    if (!DATA || !DATA.projects) return;
    $("#demo-roast-toggle").addEventListener("change", (e) => {
      demo.roastOn = e.target.checked;
      renderRoast(currentProject());
    });
    $("#demo-roast-again").addEventListener("click", () => {
      demo.roastSeed += 1;
      renderRoast(currentProject());
    });
    $$("[data-card-theme]").forEach((btn) => {
      btn.addEventListener("click", () => {
        demo.cardTheme = btn.dataset.cardTheme;
        renderCard(currentProject());
      });
    });
    renderDemo();
  }

  // ---------- Language and chrome ----------
  const initialLanguage = new URLSearchParams(location.search).get("lang");
  if (["en","fa"].includes(initialLanguage)) lang = initialLanguage;
  function applyLang(next) {
    lang = next === "fa" ? "fa" : "en";
    try {
      localStorage.setItem("vibelint-site-lang", lang);
    } catch {}
    const root = document.documentElement;
    root.lang = lang;
    root.dir = lang === "fa" ? "rtl" : "ltr";
    $$("[data-i18n]").forEach((node) => {
      const key = node.getAttribute("data-i18n");
      const value = T(key);
      if (value != null) node.textContent = value;
    });
    $$("[data-set-lang]").forEach((btn) => {
      btn.setAttribute("aria-pressed", String(btn.dataset.setLang === lang));
    });
    renderHero();
    renderInstall();
    renderDemo();
    applyTheme();
  }
  function initChrome() {
    $$("[data-set-lang]").forEach((btn) => {
      btn.addEventListener("click", () => applyLang(btn.dataset.setLang));
    });
    $("#theme-toggle").addEventListener("click", () => {
      theme = theme === "dark" ? "light" : "dark";
      try {
        localStorage.setItem("vibelint-site-theme", theme);
      } catch {}
      applyTheme();
    });
    const toggle = $("#menu-toggle");
    const nav = $("#primary-nav");
    const setOpen = (open) => {
      nav.classList.toggle("open", open);
      toggle.setAttribute("aria-expanded", String(open));
    };
    toggle.addEventListener("click", () => setOpen(!nav.classList.contains("open")));
    nav.addEventListener("click", (e) => {
      if (e.target.closest("a")) setOpen(false);
    });
    document.addEventListener("keydown", (e) => {
      if (e.key === "Escape" && nav.classList.contains("open")) {
        setOpen(false);
        toggle.focus();
      }
    });
    document.addEventListener("click", (e) => {
      if (!nav.classList.contains("open")) return;
      if (nav.contains(e.target) || toggle.contains(e.target)) return;
      setOpen(false);
    });
  }

  document.addEventListener("DOMContentLoaded", () => {
    applyTheme();
    initChrome();
    initHero();
    initInstall();
    initDemo();
    applyLang(lang);
  });
})();
