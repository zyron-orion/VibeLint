(() => {
  "use strict";
  const data = JSON.parse(document.getElementById("report-data").textContent);
  const {
    coverage: c,
    summary: s,
    findings: all,
    diagnostics,
    health,
    roast,
    roast_catalog: roastCatalog,
  } = data;
  const projects = Array.isArray(data.projects) ? data.projects : [];
  const generatedSummary = data.generated_summary || null;
  const scanStats = data.scan_stats || null;
  const scopeSummary = data.scope || null;
  const comparison = data.comparison || null;
  const codeSnippets = data.snippets || {};
  const diff = data.mode === "diff";
  const root = document.getElementById("app"),
    $ = (id) => document.getElementById(id);
  let fa = navigator.language.startsWith("fa");
  try {
    const lang = localStorage.getItem("vibelint.locale");
    if (lang) fa = lang === "fa";
  } catch {}
  if (document.documentElement.dataset.locale) fa = document.documentElement.dataset.locale === "fa";
  const t = (en, ir) => (fa ? ir : en),
    num = (n) => Number(n).toLocaleString(t("en", "fa-IR"));
  const fmt = (n, digits) =>
    Number(n).toLocaleString(t("en", "fa-IR"), {
      maximumFractionDigits: digits == null ? 2 : digits,
    });
  const labels = {
    high: ["High", "زیاد"],
    medium: ["Medium", "متوسط"],
    low: ["Low", "کم"],
    info: ["Info", "اطلاعات"],
    introduced: ["Introduced", "جدید"],
    resolved: ["Resolved", "رفع‌شده"],
    existing: ["Existing", "قبلی"],
    unknown: ["Unknown", "نامشخص"],
    current: ["Current", "فعلی"],
    DEAD001: ["Unreachable module", "ماژول خارج از دسترس"],
    DEAD002: ["Unused function", "تابع بدون استفاده"],
    DUP001: ["Duplicate code", "کد تکراری"],
    DEP001: ["Dependency cycle", "چرخهٔ وابستگی"],
    DEP002: ["Unused dependency", "وابستگی بدون استفاده"],
    CPLX001: ["Complex function", "تابع پیچیده"],
    error: ["Error", "خطا"],
    warning: ["Warning", "هشدار"],
    other: ["Other", "سایر"],
  };
  const label = (k) => (Object.hasOwn(labels, k) ? t(...labels[k]) : k);
  const language = (k) =>
    ({
      typescript: "TypeScript",
      javascript: "JavaScript",
      jsx: "JSX",
      tsx: "TSX",
      vue: "Vue",
      svelte: "Svelte",
      html: "HTML",
      css: "CSS",
      scss: "SCSS",
      sql: "SQL",
      json: "JSON",
      yaml: "YAML",
      toml: "TOML",
      xml: "XML",
      markdown: "Markdown",
      dockerfile: "Dockerfile",
      csharp: "C#",
      cpp: "C++",
      powershell: "PowerShell",
      shell: "Shell",
    })[k] || k.charAt(0).toUpperCase() + k.slice(1);
  const catTitle = (k) =>
    ({
      dead: t("Dead code", "کد مرده"),
      duplicates: t("Duplicates", "کد تکراری"),
      complexity: t("Complexity", "پیچیدگی"),
      deps: t("Dependencies", "وابستگی‌ها"),
    })[k] || k;
  const gradeWord = (g) =>
    ({
      "A+": t("Excellent", "عالی"),
      A: t("Great", "خیلی خوب"),
      B: t("Good", "خوب"),
      C: t("Needs improvement", "نیاز به بهبود"),
      D: t("Poor", "ضعیف"),
      F: t("Critical", "بحرانی"),
    })[g] || t("Insufficient data", "دادهٔ ناکافی");
  const tips = {
    DEAD001:
      "نقطه‌های ورود و بارگذاری پویا را بررسی کنید. اگر ماژول واقعاً استفاده نمی‌شود، آن را حذف کنید.",
    DEAD002:
      "قبل از حذف، کاربردهای غیرمستقیم تابع و فراخوانی‌های فریم‌ورک را بررسی کنید.",
    DUP001:
      "رفتار بخش‌های مشابه را مقایسه کنید و در صورت یکسان بودن، منطق مشترک را به تابع جداگانه منتقل کنید.",
    CPLX001:
      "شاخه‌های مستقل تابع را جدا کنید و مسیرهای تصمیم‌گیری را با تست پوشش دهید.",
    DEP001:
      "مسیر وابستگی را بررسی کنید و کد مشترک را به ماژول مستقل منتقل کنید.",
    DEP002:
      "قبل از حذف، کاربردهای وابستگی در اسکریپت‌ها و تنظیمات پروژه را بررسی کنید.",
  };
  const icons = {
    grid: "M3 3h7v7H3zM14 3h7v7h-7zM3 14h7v7H3zM14 14h7v7h-7z",
    pie: "M10 3a9 9 0 1 0 11 11H10z M14 2v8h8a9 9 0 0 0-8-8Z",
    list: "M4 5h1m4 0h11M4 12h1m4 0h11M4 19h1m4 0h11",
    logo: "M2 5l7 14L16 5M14 19l7-14",
    refresh: "M3 11a9 9 0 1 1 2 7M3 4v7h7",
    save: "M12 3v12m-5-5 5 5 5-5M4 16v5h16v-5",
    print: "M6 9V3h12v6M6 17H3V9h18v8h-3M6 14h12v7H6zM17 11h1",
    search: "M17 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0M15 15l6 6",
    files: "M5 3h9l5 5v13H5zM13 3v6h6M8 13h8M8 17h5",
    skip: "M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M8 12h8",
    fail: "M12 3 2 21h20zM12 10v4m0 3v.2",
    check: "M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M8 12l3 3 5-6",
    code: "M7 7l-5 5 5 5m10-10 5 5-5 5M14 4l-4 16",
    catdead: "M8 6 2 12l6 6M16 6l6 6-6 6M14 3l-4 18",
    catduplicates: "M9 8h11v13H9zM5 17H3V3h11v2",
    catdeps: "M9 2h6v6H9zM2 16h6v6H2zM16 16h6v6h-6zM12 8v4M5 16v-4h14v4",
    catcomplexity: "M2 12h5l3-9 4 18 3-9h5",
    arrow: "M6 9l6 6 6-6",
    bars: "M4 20V10m8 10V4m8 16v-7",
    copy: "M9 8h11v13H9zM5 17H3V3h11v2",
  };
  function icon(key) {
    const svg = document.createElementNS("http://www.w3.org/2000/svg", "svg"),
      path = document.createElementNS(svg.namespaceURI, "path");
    svg.setAttribute("viewBox", "0 0 24 24");
    svg.setAttribute("aria-hidden", "true");
    path.setAttribute("d", icons[key]);
    svg.append(path);
    return svg;
  }
  let _vlIcon3dSeq = 0;
  const VL_ICON3D_PALETTES = {
    brand: ["#ffd08a", "#ff7421", "#a83605", "#4d1702"],
    smart: ["#ffc470", "#f46319", "#a93506", "#5c1b03"],
    fix: ["#ff9f94", "#ee4c3b", "#9e2217", "#4f0f09"],
    prompt: ["#c4b5fd", "#7353ff", "#4328b8", "#221066"],
    performance: ["#ffe680", "#f59e0b", "#b45309", "#5c2804"],
    security: ["#6ee7d2", "#10b981", "#047857", "#023c2b"],
    quality: ["#7dd3fc", "#2563eb", "#1e40af", "#0f2057"],
    user: ["#e2d5c7", "#8f7a68", "#57473a", "#2b211a"],
    dead: ["#ffc470", "#f26419", "#aa3705", "#521a02"],
    duplicates: ["#c4b5fd", "#7c5cf5", "#4c2fc4", "#241366"],
    complexity: ["#6ee7d2", "#0f9f82", "#066653", "#03362c"],
    deps: ["#93c5fd", "#3b82f6", "#1d4ed8", "#10286e"],
    health: ["#ffc470", "#f46319", "#a93506", "#5c1b03"],
    pie: ["#fda4af", "#f43f5e", "#be123c", "#59081d"],
    bars: ["#a5b4fc", "#6366f1", "#4338ca", "#1f1a6b"],
    files: ["#93c5fd", "#3b82f6", "#1d4ed8", "#10286e"],
    list: ["#fdba74", "#ea580c", "#9a3412", "#4d1a08"],
    share: ["#d8b4fe", "#9333ea", "#6b21a8", "#350d54"],
    roast: ["#fca5a5", "#ef4444", "#b91c1c", "#590b0b"],
    compare: ["#7dd3fc", "#0284c7", "#075985", "#042c44"],
    languages: ["#fcd34d", "#d97706", "#92400e", "#471e04"],
    scope: ["#6ee7b7", "#059669", "#065f46", "#033023"],
    folder: ["#fde68a", "#f59e0b", "#b45309", "#5c2804"],
    history: ["#c4b5fd", "#7c3aed", "#5b21b6", "#2b0d59"],
    grid: ["#a5b4fc", "#6366f1", "#4338ca", "#1e1b4b"],
    chat: ["#ffd08a", "#f97316", "#c2410c", "#5c1b03"],
    sun: ["#fef08a", "#f59e0b", "#d97706", "#78350f"],
    moon: ["#c7d2fe", "#6366f1", "#3730a3", "#1e1b4b"],
    summary: ["#99f6e4", "#14b8a6", "#0f766e", "#042f2e"],
    download: ["#bae6fd", "#0ea5e9", "#0369a1", "#082f49"],
    print: ["#cbd5e1", "#64748b", "#334155", "#0f172a"],
    warning: ["#fed7aa", "#f97316", "#dc2626", "#5c1108"],
    skipped: ["#e2e8f0", "#94a3b8", "#475569", "#1e293b"],
    ok: ["#a7f3d0", "#10b981", "#047857", "#022c22"],
  };
  const VL_ICON3D_GLYPHS = {
    brand: () => [
      { tag: "path", attrs: { d: "M22 9.5l2.8 7.2L32 19.5l-7.2 2.8L22 29.5l-2.8-7.2L12 19.5l7.2-2.8z", "stroke-width": "0.8", "stroke-linejoin": "round" } },
      { tag: "path", attrs: { d: "M31.5 25l1.1 2.9 2.9 1.1-2.9 1.1-1.1 2.9-1.1-2.9-2.9-1.1 2.9-1.1z", stroke: "none" } },
    ],
    fix: () => [{ tag: "path", attrs: { d: "M26.6 11.4a5.2 5.2 0 0 0-6.8 6.4l-7.4 7.4a2.8 2.8 0 1 0 4 4l7.4-7.4a5.2 5.2 0 0 0 6.4-6.8l-3.1 3.1-3.6-3.6z", "stroke-width": "0.8", "stroke-linejoin": "round" } }],
    prompt: () => [
      { tag: "path", attrs: { d: "M13 13.5h18a2.5 2.5 0 0 1 2.5 2.5v10A2.5 2.5 0 0 1 31 28.5H13a2.5 2.5 0 0 1-2.5-2.5V16a2.5 2.5 0 0 1 2.5-2.5z", fill: "none", "stroke-width": "2.4" } },
      { tag: "path", attrs: { d: "M15.5 18l3.5 3-3.5 3M22.5 24h6", fill: "none", "stroke-width": "2.4", "stroke-linecap": "round", "stroke-linejoin": "round" } },
    ],
    performance: () => [{ tag: "path", attrs: { d: "M24.2 9.5L13.5 22.5h7.6l-1.3 8L30.5 17.5h-7.6z", "stroke-width": "0.9", "stroke-linejoin": "round" } }],
    security: (bot) => [
      { tag: "path", attrs: { d: "M22 9.8l10 3.7v6.8c0 5.4-4 9.5-10 11.4-6-1.9-10-6-10-11.4v-6.8z", "stroke-width": "1", "stroke-linejoin": "round", "fill-opacity": "0.95" } },
      { tag: "path", attrs: { d: "M18 20.5l2.8 2.8 5.6-5.8", fill: "none", stroke: bot, "stroke-width": "2.6", "stroke-linecap": "round", "stroke-linejoin": "round" } },
    ],
    quality: () => [
      { tag: "rect", attrs: { x: "12.5", y: "21", width: "4.6", height: "8.8", rx: "1.6", stroke: "none" } },
      { tag: "rect", attrs: { x: "19.7", y: "15.2", width: "4.6", height: "14.6", rx: "1.6", stroke: "none" } },
      { tag: "rect", attrs: { x: "26.9", y: "10.5", width: "4.6", height: "19.3", rx: "1.6", stroke: "none" } },
    ],
    user: () => [
      { tag: "circle", attrs: { cx: "22", cy: "15.5", r: "5", stroke: "none" } },
      { tag: "path", attrs: { d: "M12.8 29.5a9.2 9.2 0 0 1 18.4 0c0 1-.8 1.5-1.8 1.5H14.6c-1 0-1.8-.5-1.8-1.5z", stroke: "none" } },
    ],
    dead: () => [{ tag: "path", attrs: { d: "M16.5 14.5L10.5 20.5l6 6M27.5 14.5l6 6-6 6M24 12.5l-4 16", fill: "none", "stroke-width": "2.6", "stroke-linecap": "round", "stroke-linejoin": "round" } }],
    duplicates: () => [
      { tag: "rect", attrs: { x: "15.5", y: "11", width: "14.5", height: "14.5", rx: "3", fill: "none", "stroke-width": "2.4" } },
      { tag: "rect", attrs: { x: "12.5", y: "15.5", width: "14.5", height: "14.5", rx: "3", stroke: "none", "fill-opacity": "0.95" } },
    ],
    complexity: () => [{ tag: "path", attrs: { d: "M10.5 21h4.5l3-7.5 4.2 14 3.3-6.5h8", fill: "none", "stroke-width": "2.8", "stroke-linecap": "round", "stroke-linejoin": "round" } }],
    deps: () => [
      { tag: "rect", attrs: { x: "18.5", y: "10", width: "7", height: "6", rx: "1.8", stroke: "none" } },
      { tag: "rect", attrs: { x: "11", y: "23.5", width: "7", height: "6", rx: "1.8", stroke: "none" } },
      { tag: "rect", attrs: { x: "26", y: "23.5", width: "7", height: "6", rx: "1.8", stroke: "none" } },
      { tag: "path", attrs: { d: "M22 16v4M14.5 23.5v-3.5h15v3.5", fill: "none", "stroke-width": "2.2", "stroke-linecap": "round", "stroke-linejoin": "round" } },
    ],
    health: () => [{ tag: "path", attrs: { d: "M22 29.5s-9.5-5.6-9.5-12a5.3 5.3 0 0 1 9.5-3.2 5.3 5.3 0 0 1 9.5 3.2c0 6.4-9.5 12-9.5 12z", stroke: "none" } }],
    pie: () => [
      { tag: "path", attrs: { d: "M21 11.2v10.2h10.2A10.2 10.2 0 1 1 21 11.2z", stroke: "none" } },
      { tag: "path", attrs: { d: "M24 9.5a10 10 0 0 1 9.2 9.2H24z", stroke: "none", "fill-opacity": "0.85" } },
    ],
    files: (bot) => [
      { tag: "path", attrs: { d: "M15 10.5h9l6 6V29a2 2 0 0 1-2 2H15a2 2 0 0 1-2-2V12.5a2 2 0 0 1 2-2z", stroke: "none" } },
      { tag: "path", attrs: { d: "M16.5 21h9M16.5 25h6.5", fill: "none", stroke: bot, "stroke-width": "2.1", "stroke-linecap": "round" } },
    ],
    list: () => [
      { tag: "circle", attrs: { cx: "13.5", cy: "14.5", r: "1.9", stroke: "none" } },
      { tag: "circle", attrs: { cx: "13.5", cy: "20.5", r: "1.9", stroke: "none" } },
      { tag: "circle", attrs: { cx: "13.5", cy: "26.5", r: "1.9", stroke: "none" } },
      { tag: "rect", attrs: { x: "18", y: "13.2", width: "13.5", height: "2.6", rx: "1.3", stroke: "none" } },
      { tag: "rect", attrs: { x: "18", y: "19.2", width: "13.5", height: "2.6", rx: "1.3", stroke: "none" } },
      { tag: "rect", attrs: { x: "18", y: "25.2", width: "10", height: "2.6", rx: "1.3", stroke: "none" } },
    ],
    share: () => [
      { tag: "rect", attrs: { x: "11.5", y: "12", width: "21", height: "16", rx: "3", fill: "none", "stroke-width": "2.4" } },
      { tag: "circle", attrs: { cx: "17.5", cy: "17.5", r: "2", stroke: "none" } },
      { tag: "path", attrs: { d: "M13 25l5.2-5 4 3.8 3.2-3 5.2 4.2", fill: "none", "stroke-width": "2.2", "stroke-linecap": "round", "stroke-linejoin": "round" } },
    ],
    roast: () => [{ tag: "path", attrs: { d: "M22 9.5c2.2 3.2 7.5 6.8 7.5 12.2a7.5 7.5 0 0 1-15 0c0-2.6 1.2-5 2.8-6.8.2 1.9 1.2 3.2 2.4 3.6C19 15 20 12.2 22 9.5z", stroke: "none" } }],
    compare: () => [{ tag: "path", attrs: { d: "M12 16.5h17M25 12.5l4 4-4 4M32 24.5H15M19 20.5l-4 4 4 4", fill: "none", "stroke-width": "2.5", "stroke-linecap": "round", "stroke-linejoin": "round" } }],
    scope: () => [
      { tag: "rect", attrs: { x: "11.5", y: "14", width: "21", height: "15", rx: "3", stroke: "none" } },
      { tag: "path", attrs: { d: "M17.5 14v-2.2a2 2 0 0 1 2-2h5a2 2 0 0 1 2 2V14", fill: "none", "stroke-width": "2.3" } },
    ],
    folder: () => [{ tag: "path", attrs: { d: "M11.5 14.5a2.2 2.2 0 0 1 2.2-2.2h5l2.6 2.8h9a2.2 2.2 0 0 1 2.2 2.2v9.5a2.2 2.2 0 0 1-2.2 2.2H13.7a2.2 2.2 0 0 1-2.2-2.2z", stroke: "none" } }],
    history: () => [
      { tag: "circle", attrs: { cx: "22", cy: "20.5", r: "9.5", fill: "none", "stroke-width": "2.6" } },
      { tag: "path", attrs: { d: "M22 15.2v5.6l3.8 2.4", fill: "none", "stroke-width": "2.6", "stroke-linecap": "round", "stroke-linejoin": "round" } },
    ],
    grid: () => [
      { tag: "rect", attrs: { x: "11.5", y: "10.5", width: "8.8", height: "8.8", rx: "2.4", stroke: "none" } },
      { tag: "rect", attrs: { x: "23.7", y: "10.5", width: "8.8", height: "8.8", rx: "2.4", stroke: "none", "fill-opacity": "0.86" } },
      { tag: "rect", attrs: { x: "11.5", y: "22.7", width: "8.8", height: "8.8", rx: "2.4", stroke: "none", "fill-opacity": "0.86" } },
      { tag: "rect", attrs: { x: "23.7", y: "22.7", width: "8.8", height: "8.8", rx: "2.4", stroke: "none" } },
    ],
    chat: (bot) => [
      { tag: "path", attrs: { d: "M12 12.5h20a2.8 2.8 0 0 1 2.8 2.8v10.2a2.8 2.8 0 0 1-2.8 2.8H20l-5.8 4.4v-4.4H12a2.8 2.8 0 0 1-2.8-2.8V15.3A2.8 2.8 0 0 1 12 12.5z", stroke: "none" } },
      { tag: "circle", attrs: { cx: "16.5", cy: "20.4", r: "1.7", fill: bot, stroke: "none" } },
      { tag: "circle", attrs: { cx: "22", cy: "20.4", r: "1.7", fill: bot, stroke: "none" } },
      { tag: "circle", attrs: { cx: "27.5", cy: "20.4", r: "1.7", fill: bot, stroke: "none" } },
    ],
    sun: () => [
      { tag: "circle", attrs: { cx: "22", cy: "20.5", r: "5.2", stroke: "none" } },
      { tag: "path", attrs: { d: "M22 10.2v2.6M22 28.2v2.6M11.7 20.5h2.6M29.7 20.5h2.6M14.7 13.2l1.9 1.9M27.4 25.9l1.9 1.9M29.3 13.2l-1.9 1.9M16.6 25.9l-1.9 1.9", fill: "none", "stroke-width": "2.4", "stroke-linecap": "round" } },
    ],
    moon: () => [
      { tag: "path", attrs: { d: "M28.8 24.4A9.2 9.2 0 0 1 17.6 13.2a9.2 9.2 0 1 0 11.2 11.2z", stroke: "none" } },
      { tag: "circle", attrs: { cx: "28", cy: "13.5", r: "1.6", stroke: "none", "fill-opacity": "0.85" } },
    ],
    summary: (bot) => [
      { tag: "path", attrs: { d: "M15 10.5h9.5l5.5 5.5V29a2 2 0 0 1-2 2H15a2 2 0 0 1-2-2V12.5a2 2 0 0 1 2-2z", stroke: "none" } },
      { tag: "path", attrs: { d: "M16.5 20.5h9M16.5 24.8h6.2", fill: "none", stroke: bot, "stroke-width": "2.2", "stroke-linecap": "round" } },
    ],
    download: () => [{ tag: "path", attrs: { d: "M22 10.5v13M16.5 18.5L22 24l5.5-5.5M12.5 25.5v3a2 2 0 0 0 2 2h15a2 2 0 0 0 2-2v-3", fill: "none", "stroke-width": "2.8", "stroke-linecap": "round", "stroke-linejoin": "round" } }],
    print: (bot) => [
      { tag: "path", attrs: { d: "M15.5 15v-4.2a1.5 1.5 0 0 1 1.5-1.5h10a1.5 1.5 0 0 1 1.5 1.5V15", fill: "none", "stroke-width": "2.3" } },
      { tag: "rect", attrs: { x: "11", y: "15", width: "22", height: "10.5", rx: "2.6", stroke: "none" } },
      { tag: "rect", attrs: { x: "15.5", y: "22", width: "13", height: "8.2", rx: "1.6", fill: "#fff", stroke: bot, "stroke-width": "1.6" } },
    ],
    warning: (bot) => [
      { tag: "path", attrs: { d: "M22 10.2l11.2 19.6a1.6 1.6 0 0 1-1.4 2.4H12.2a1.6 1.6 0 0 1-1.4-2.4z", stroke: "none", "stroke-linejoin": "round" } },
      { tag: "rect", attrs: { x: "20.7", y: "16.8", width: "2.6", height: "7.2", rx: "1.3", fill: bot, stroke: "none" } },
      { tag: "circle", attrs: { cx: "22", cy: "27.4", r: "1.6", fill: bot, stroke: "none" } },
    ],
    skipped: (bot) => [
      { tag: "circle", attrs: { cx: "22", cy: "20.5", r: "10", stroke: "none" } },
      { tag: "rect", attrs: { x: "16.2", y: "19", width: "11.6", height: "3", rx: "1.5", fill: bot, stroke: "none" } },
    ],
    ok: (bot) => [
      { tag: "circle", attrs: { cx: "22", cy: "20.5", r: "10", stroke: "none" } },
      { tag: "path", attrs: { d: "M17.2 20.6l3.3 3.3 6.5-6.6", fill: "none", stroke: bot, "stroke-width": "2.8", "stroke-linecap": "round", "stroke-linejoin": "round" } },
    ],
  };
  VL_ICON3D_GLYPHS.smart = VL_ICON3D_GLYPHS.brand;
  VL_ICON3D_GLYPHS.bars = VL_ICON3D_GLYPHS.quality;
  VL_ICON3D_GLYPHS.languages = VL_ICON3D_GLYPHS.quality;

  function vlIcon3d(kind, size = 34) {
    const ns = "http://www.w3.org/2000/svg";
    const mk = makeSvgNode;
    const uid = "vl3d_" + (++_vlIcon3dSeq) + "_" + kind;
    const [top, mid, bot, deep] = VL_ICON3D_PALETTES[kind] || VL_ICON3D_PALETTES.brand;
    const s = mk("svg", { viewBox: "0 0 44 44", width: size, height: size, class: "icon3d", "aria-hidden": "true" });
    const defs = mk("defs");
    const bodyGrad = mk("linearGradient", { id: uid + "_b", x1: "0%", y1: "0%", x2: "100%", y2: "100%" });
    bodyGrad.append(mk("stop", { offset: "0%", "stop-color": top }), mk("stop", { offset: "48%", "stop-color": mid }), mk("stop", { offset: "100%", "stop-color": bot }));
    const glossGrad = mk("linearGradient", { id: uid + "_g", x1: "0%", y1: "0%", x2: "0%", y2: "100%" });
    glossGrad.append(mk("stop", { offset: "0%", "stop-color": "#fff", "stop-opacity": "0.52" }), mk("stop", { offset: "100%", "stop-color": "#fff", "stop-opacity": "0" }));
    const baseGrad = mk("linearGradient", { id: uid + "_d", x1: "0%", y1: "0%", x2: "100%", y2: "100%" });
    baseGrad.append(mk("stop", { offset: "0%", "stop-color": bot }), mk("stop", { offset: "100%", "stop-color": deep }));
    const glyphGrad = mk("linearGradient", { id: uid + "_w", x1: "0%", y1: "0%", x2: "0%", y2: "100%" });
    glyphGrad.append(mk("stop", { offset: "0%", "stop-color": "#fff" }), mk("stop", { offset: "100%", "stop-color": "#fff5eb", "stop-opacity": "0.92" }));
    const clip = mk("clipPath", { id: uid + "_clip" });
    clip.append(mk("rect", { x: "4", y: "3", width: "36", height: "34", rx: "11" }));
    defs.append(bodyGrad, glossGrad, baseGrad, glyphGrad, clip);
    s.append(
      defs,
      mk("ellipse", { cx: "22", cy: "39.5", rx: "14", ry: "2.8", fill: deep, opacity: "0.28" }),
      mk("rect", { x: "4", y: "6.5", width: "36", height: "33.5", rx: "11", fill: `url(#${uid}_d)` }),
      mk("rect", { x: "4", y: "3", width: "36", height: "34", rx: "11", fill: `url(#${uid}_b)` }),
      mk("rect", { x: "4.6", y: "3.6", width: "34.8", height: "32.8", rx: "10.4", fill: "none", stroke: "#fff", "stroke-opacity": "0.34", "stroke-width": "1" }),
      mk("path", { d: "M10 4.5h24a8 8 0 0 1 7.6 5.6c-4.8 4.4-12 7.2-19.6 7.2S7.2 14.5 2.4 10.1A8 8 0 0 1 10 4.5z", fill: `url(#${uid}_g)`, opacity: "0.75", "clip-path": `url(#${uid}_clip)` }),
    );
    const builder = VL_ICON3D_GLYPHS[kind];
    if (builder) {
      const sh = mk("g", { transform: "translate(0 1.4)", opacity: "0.26", fill: deep, stroke: deep });
      const fg = mk("g", { fill: `url(#${uid}_w)`, stroke: "#fff", "stroke-opacity": "0.9" });
      for (const c of builder(bot)) { sh.append(mk(c.tag, c.attrs)); fg.append(mk(c.tag, c.attrs)); }
      s.append(sh, fg);
    }
    return s;
  }
  window.vlIcon3d = vlIcon3d;
  function vlBrandLogo3d(size = 50) {
    const ns = "http://www.w3.org/2000/svg";
    const mk = makeSvgNode;
    const uid = "vlLogo3d_" + (++_vlIcon3dSeq);
    const s = mk("svg", {
      viewBox: "0 0 64 64",
      width: size,
      height: size,
      class: "brandLogo3d",
      "aria-hidden": "true",
    });
    const defs = mk("defs");
    // Warm soft 3D shadow
    const shadow = mk("filter", { id: uid + "_sh", x: "-20%", y: "-20%", width: "140%", height: "150%" });
    shadow.append(mk("feDropShadow", { dx: "0", dy: "4", stdDeviation: "4", "flood-color": "#b83e06", "flood-opacity": "0.28" }));
    // Signature VibeLint warm amber -> tangerine -> burnt orange face
    const faceGrad = mk("linearGradient", { id: uid + "_face", x1: "12%", y1: "0%", x2: "88%", y2: "100%" });
    faceGrad.append(
      mk("stop", { offset: "0%", "stop-color": "#ffc978" }),
      mk("stop", { offset: "45%", "stop-color": "#ff741e" }),
      mk("stop", { offset: "100%", "stop-color": "#c93f06" }),
    );
    // Sculpted extruded bottom slab
    const baseGrad = mk("linearGradient", { id: uid + "_base", x1: "0%", y1: "0%", x2: "100%", y2: "100%" });
    baseGrad.append(
      mk("stop", { offset: "0%", "stop-color": "#b53706" }),
      mk("stop", { offset: "100%", "stop-color": "#6e1f03" }),
    );
    // Silky glass specular sheen
    const glossGrad = mk("linearGradient", { id: uid + "_gloss", x1: "0%", y1: "0%", x2: "0%", y2: "100%" });
    glossGrad.append(
      mk("stop", { offset: "0%", "stop-color": "#ffffff", "stop-opacity": "0.46" }),
      mk("stop", { offset: "100%", "stop-color": "#ffffff", "stop-opacity": "0" }),
    );
    // Elevated ivory-white glyph gradient
    const glyphGrad = mk("linearGradient", { id: uid + "_w", x1: "0%", y1: "0%", x2: "0%", y2: "100%" });
    glyphGrad.append(
      mk("stop", { offset: "0%", "stop-color": "#ffffff" }),
      mk("stop", { offset: "100%", "stop-color": "#fff1e0" }),
    );
    const clip = mk("clipPath", { id: uid + "_clip" });
    clip.append(mk("rect", { x: "6", y: "5", width: "52", height: "50", rx: "16" }));
    defs.append(shadow, faceGrad, baseGrad, glossGrad, glyphGrad, clip);
    s.append(defs);

    const g = mk("g", { filter: `url(#${uid}_sh)`, stroke: "none" });
    // Extruded 3D bottom lip
    g.append(mk("rect", { x: "6", y: "10", width: "52", height: "49", rx: "16", fill: `url(#${uid}_base)` }));
    // Main glossy squircle body
    g.append(mk("rect", { x: "6", y: "5", width: "52", height: "50", rx: "16", fill: `url(#${uid}_face)` }));
    // Top glass reflection arc
    g.append(mk("path", { d: "M16 6.5h32a12 12 0 0 1 11.2 7.8C52 21.5 42.5 25 32 25S12 21.5 4.8 14.3A12 12 0 0 1 16 6.5z", fill: `url(#${uid}_gloss)`, "clip-path": `url(#${uid}_clip)` }));
    // Crisp subtle inner bevel rim
    g.append(mk("rect", { x: "7", y: "6", width: "50", height: "48", rx: "15", fill: "none", stroke: "#ffffff", "stroke-opacity": "0.38", "stroke-width": "1.2" }));

    // Cohesive 3D shadow for the signature V// mark
    const sh = mk("g", { transform: "translate(0 2)", fill: "#7d2604", opacity: "0.3", stroke: "none" });
    sh.append(
      mk("path", { d: "M16.5 19.8a3.1 3.1 0 0 1 5.8-1.3L30.2 39l6.7-19.5a3.1 3.1 0 0 1 5.9 2L33.2 44.2a3.3 3.3 0 0 1-6.2.1z" }),
      mk("path", { d: "M43.2 21.2a2.5 2.5 0 0 1 4.7 1.8l-7.2 19.2a2.5 2.5 0 0 1-4.7-1.8z" }),
    );
    g.append(sh);

    // Signature crisp white 3D V// mark
    g.append(mk("path", {
      d: "M16.5 19.8a3.1 3.1 0 0 1 5.8-1.3L30.2 39l6.7-19.5a3.1 3.1 0 0 1 5.9 2L33.2 44.2a3.3 3.3 0 0 1-6.2.1z",
      fill: `url(#${uid}_w)`,
    }));
    g.append(mk("path", {
      d: "M43.2 21.2a2.5 2.5 0 0 1 4.7 1.8l-7.2 19.2a2.5 2.5 0 0 1-4.7-1.8z",
      fill: `url(#${uid}_w)`,
      opacity: "0.86",
    }));

    s.append(g);
    return s;
  }

  function box(cls, ...kids) {
    return el("div", cls, ...kids);
  }

  function code(text) {
    return el("bdi", "mono", text);
  }
  function identified(n, id) {
    n.id = id;
    return n;
  }
  function toggle(b, on) {
    b.setAttribute("aria-pressed", String(on));
    return b;
  }
  const sev = ["high", "medium", "low", "info"],
    colors = ["#cb3d38", "#ff7024", "#28a493", "#78738e"];
  let q = "",
    filters = {},
    sort = "default",
    page = 1,
    expanded = new Set(),
    limit = 40,
    projectLimit = 60;
  const ui = {
    cardTheme: "light",
    cardSize: "social",
    project: "",
    includeRoast: !!roast,
    roastSeed: roast ? roast.seed : 0,
    roastShown: !!roast,
    aiMode: "summary",
    aiFinding: "",
    aiGoal: "explain",
    aiProject: "",
    aiLanguage: "",
    aiModule: "",
    theme: "light",
  };
  const selectedFindings = new Set();
  function findingClass(f) {
    if (f.severity === "high" || (f.confidence === "high" && f.severity === "medium")) return "issue";
    return "suggestion";
  }
  const aiState = {
    loading: false,
    controller: null,
    cancelled: false,
    seq: 0,
    lastText: "",
    lastContext: false,
    lastGoal: "explain",
  };
  let aiControls = null;
  function resetAiRequest() {
    aiState.seq += 1;
    if (aiState.controller) {
      try {
        aiState.controller.abort();
      } catch {}
    }
    aiState.loading = false;
    aiState.controller = null;
    aiState.cancelled = false;
    aiState.lastText = "";
    aiState.lastContext = false;
    aiState.lastGoal = "explain";
    ui.aiMode = "summary";
    ui.aiFinding = "";
    ui.aiGoal = "explain";
  }
  const path = (f) => f.location.path,
    loc = (l) => l.path + ":" + l.line + ":" + l.column;

  // Nearest detected project root for a repository-relative path.
  function projectRootFor(filePath) {
    let best = null;
    for (const p of projects) {
      const r = p.root || "";
      const inside = !r || filePath === r || filePath.startsWith(r + "/");
      if (inside && (best === null || r.length > (best.root || "").length)) best = p;
    }
    return best ? best.root || "." : "";
  }
  function projectOptionValue(p) {
    return p.root || ".";
  }
  function projectLabel(root) {
    if (!root) return t("All projects", "همهٔ پروژه‌ها");
    const p = projects.find((x) => (x.root || ".") === root || (x.root || "") === root);
    if (!p) return root;
    return p.root ? `${p.name} · ${p.root}` : `${p.name} · .`;
  }

  function faPick(m, rtlValue, ltrValue) {
    if (m.fa) return rtlValue;
    return ltrValue;
  }

  // ---------- Health score ----------
  const unitFa = {
    modules: "ماژول",
    functions: "تابع",
    "clone-eligible functions": "تابع واجد شرایط تشخیص تکرار",
    "cycle-capable modules": "ماژول قابل بررسی چرخه",
    "measurable dependencies": "وابستگی قابل اندازه‌گیری",
  };
  function ruleNoteFa(note) {
    if (note === "disabled by --only") return "با گزینهٔ --only غیرفعال شده است";
    if (note.startsWith("no analyzed source modules"))
      return "هیچ ماژول سورس تحلیل‌شده‌ای وجود ندارد";
    if (note.startsWith("no functions were found"))
      return "در فایل‌های تحلیل‌شده تابعی پیدا نشد";
    if (note.startsWith("no function body reached"))
      return "هیچ بدنهٔ تابعی به آستانهٔ توکن تشخیص تکرار نرسید";
    if (note.startsWith("fewer than two cycle-capable"))
      return "ماژول‌های قابل بررسی چرخه کمتر از دو هستند";
    if (note.startsWith("import evidence is incomplete"))
      return "شواهد import برای برخی پکیج‌ها ناقص است، پس وابستگی بلااستفاده قابل اندازه‌گیری نیست";
    if (note.startsWith("no measurable direct runtime dependencies"))
      return "وابستگی مستقیم قابل اندازه‌گیری در package.json وجود ندارد";
    return note;
  }
  function ruleFindings(cat, id) {
    const rule = cat.rules.find((r) => r.rule_id === id);
    return rule ? rule.findings : 0;
  }
  function pushCleanSuggestion(out, cat, message) {
    const any = cat.rules.some((r) => r.applicable);
    if (!out.length && any) out.push(message);
  }
  function deadSuggestions(cat) {
    const out = [];
    const modules = ruleFindings(cat, "DEAD001");
    const functions = ruleFindings(cat, "DEAD002");
    if (modules)
      out.push(
        `${num(modules)} ماژول خارج از دسترس را پس از بررسی نقاط ورود پویا حذف یا دوباره متصل کنید.`,
      );
    if (functions)
      out.push(
        `${num(functions)} تابع بدون ارجاع را حذف کنید یا فراخوانی‌هایش را برگردانید.`,
      );
    pushCleanSuggestion(out, cat, "در محدودهٔ اندازه‌گیری‌شده کد مرده‌ای پیدا نشد.");
    return out;
  }
  function duplicatesSuggestions(cat) {
    const out = [];
    const groups = ruleFindings(cat, "DUP001");
    if (groups)
      out.push(
        `${num(groups)} گروه کد تکراری را پس از مقایسهٔ رفتار در یک تابع مشترک ادغام کنید.`,
      );
    pushCleanSuggestion(out, cat, "در بدنهٔ توابع اندازه‌گیری‌شده تکرار ساختاری پیدا نشد.");
    return out;
  }
  function complexitySuggestions(cat) {
    const out = [];
    const complex = ruleFindings(cat, "CPLX001");
    if (complex)
      out.push(`${num(complex)} تابع بالاتر از حد پیچیدگی را به توابع کوچک‌تر تقسیم کنید.`);
    pushCleanSuggestion(out, cat, "هیچ تابعی از حد پیچیدگی تعیین‌شده بالاتر نیست.");
    return out;
  }
  function depsSuggestions(cat) {
    const out = [];
    const cycles = ruleFindings(cat, "DEP001");
    const unused = ruleFindings(cat, "DEP002");
    if (cycles)
      out.push(
        `${num(cycles)} چرخهٔ وابستگی را با انتقال کد مشترک به ماژول سوم بشکنید.`,
      );
    if (unused)
      out.push(`${num(unused)} وابستگی مستقیم بلااستفاده را حذف کنید یا واقعاً import کنید.`);
    pushCleanSuggestion(out, cat, "چرخهٔ وابستگی یا وابستگی مستقیم بلااستفاده‌ای گزارش نشد.");
    return out;
  }
  const SUGGESTION_BUILDERS = {
    dead: deadSuggestions,
    duplicates: duplicatesSuggestions,
    complexity: complexitySuggestions,
    deps: depsSuggestions,
  };
  function catSuggestions(cat) {
    const builder = SUGGESTION_BUILDERS[cat.category];
    const out = builder ? builder(cat) : [];
    if (out.length) return out;
    return cat.suggestions;
  }
  function catExplain(cat) {
    if (!fa) return cat.explanation;
    const name = catTitle(cat.category);
    if (!cat.applicable) {
      const reasons = cat.rules
        .filter((r) => !r.applicable && r.note)
        .map((r) => `${r.rule_id}: ${ruleNoteFa(r.note)}`);
      return `دستهٔ «${name}» قابل اندازه‌گیری نیست و از نمرهٔ کل خارج شده است: ${reasons.join("؛ ")}`;
    }
    const parts = cat.rules
      .filter((r) => r.applicable && r.score != null)
      .map(
        (r) =>
          `${r.rule_id}: ${num(r.findings)} یافته، بار وزنی ${fmt(r.weighted_findings)} روی ${num(r.units)} ${unitFa[r.unit_name] || r.unit_name} (+${fmt(r.smoothing, 0)} هموارسازی) = چگالی ${fmt(r.density, 3)}؛ اشباع ${fmt(r.saturation)} ← ${num(r.score)}/۱۰۰`,
      );
    return `نمرهٔ ${name}: ${num(cat.score)}/۱۰۰. ${parts.join(". ")}`;
  }
  function scoreSvg(score, insuff) {
    const ns = "http://www.w3.org/2000/svg";
    const svg = document.createElementNS(ns, "svg");
    svg.setAttribute("viewBox", "0 0 160 160");
    svg.setAttribute("class", "scoreRing");
    svg.setAttribute("aria-hidden", "true");
    const r = 62,
      circ = 2 * Math.PI * r;
    const track = document.createElementNS(ns, "circle");
    track.setAttribute("cx", "80");
    track.setAttribute("cy", "80");
    track.setAttribute("r", String(r));
    track.setAttribute("class", "ringTrack");
    if (insuff) track.setAttribute("stroke-dasharray", "6 9");
    svg.append(track);
    if (!insuff && score != null) {
      const frac = Math.max(0, Math.min(1, score / 100));
      if (frac > 0.002) {
        const arc = document.createElementNS(ns, "circle");
        arc.setAttribute("cx", "80");
        arc.setAttribute("cy", "80");
        arc.setAttribute("r", String(r));
        arc.setAttribute("class", "ringArc");
        if (frac < 0.999) {
          arc.setAttribute("stroke-dasharray", `${circ * frac} ${circ}`);
          arc.setAttribute("transform", "rotate(-90 80 80)");
        }
        svg.append(arc);
      }
    }
    return svg;
  }
  function healthStatusLabel(h) {
    if (h.status === "insufficient") return t("Insufficient data", "دادهٔ ناکافی");
    if (h.status === "partial") return t("Provisional score", "نمرهٔ موقت");
    return t("Complete analysis", "تحلیل کامل");
  }
  function healthMissingText() {
    return t(
      "Health data is not embedded in this report. Run VibeLint 0.3.0 or newer to include the score.",
      "دادهٔ سلامت در این گزارش وجود ندارد. برای دریافت امتیاز، نسخهٔ ۰٫۳ یا جدیدتر وایب‌لینت را اجرا کنید.",
    );
  }
  function scoreDotClass(sc) {
    if (sc == null) return "na";
    if (sc >= 90) return "good";
    if (sc >= 70) return "warn";
    return "bad";
  }
  function healthDisclaimerText() {
    return t(
      "The health score is an indicator of the issues VibeLint can detect in the analyzed files. It is not a guarantee of correctness, security, performance or overall software quality.",
      "امتیاز سلامت فقط نشان‌دهندهٔ مشکلاتی است که وای‌ب‌لینت می‌تواند در فایل‌های تحلیل‌شده تشخیص دهد. این عدد تضمینی برای درستی، امنیت، عملکرد یا کیفیت کلی نرم‌افزار نیست.",
    );
  }
  function gradeLegend() {
    const legend = el(
      "details",
      "gradeLegend",
      el("summary", "", t("Grade scale", "مقیاس نمره")),
    );
    const gl = box("gradeScale");
    for (const [g, range] of [
      ["A+", "95–100"],
      ["A", "90–94"],
      ["B", "80–89"],
      ["C", "70–79"],
      ["D", "60–69"],
      ["F", "0–59"],
    ])
      gl.append(
        box("gradeStep", el("b", "", g), el("span", "", range), el("span", "", gradeWord(g))),
      );
    legend.append(gl);
    return legend;
  }
  function gradeInfoNode(h, hasGrade) {
    if (hasGrade) {
      return box(
        "gradeInfo",
        el("strong", "", gradeWord(h.grade)),
        el(
          "span",
          "muted",
          t(
            "The health score reflects only what VibeLint can detect.",
            "امتیاز سلامت فقط بازتاب چیزهایی است که وای‌ب‌لینت می‌تواند تشخیص دهد.",
          ),
        ),
      );
    }
    return box(
      "gradeInfo",
      el("strong", "", t("Insufficient data", "دادهٔ ناکافی")),
      el(
        "span",
        "muted",
        t(
          "No score is produced for empty, tiny or failed scans.",
          "برای پروژه‌های خالی، خیلی کوچک یا اسکن‌های ناموفق نمره‌ای صادر نمی‌شود.",
        ),
      ),
    );
  }
  function healthScoreBox(h, insuff) {
    const scoreBox = box("scoreBox");
    const ringWrap = box("ringWrap");
    ringWrap.append(scoreSvg(h.score, insuff));
    const scoreText = insuff || h.score == null ? "n/a" : num(h.score);
    const scoreUnit = insuff ? t("no score", "بدون نمره") : t("out of 100", "از ۱۰۰");
    ringWrap.append(box("scoreCenter", el("strong", "", scoreText), el("span", "", scoreUnit)));
    scoreBox.append(ringWrap);
    const hasGrade = !insuff && !!h.grade;
    const plate = box("gradePlate" + (h.grade ? "" : " na"), el("span", "", hasGrade ? h.grade : "n/a"));
    scoreBox.append(box("gradeRow", plate, gradeInfoNode(h, hasGrade)));
    scoreBox.append(gradeLegend());
    return scoreBox;
  }
  function insufficientReasons(h) {
    const reasons = [];
    const inputs = h.inputs;
    if (inputs.source_files === 0) {
      reasons.push(
        inputs.failed_files > 0
          ? t("All candidate files failed to parse.", "همهٔ فایل‌های کاندید تحلیل نشدند.")
          : t(
              "No supported source files were analyzed.",
              "هیچ فایل سورس پشتیبانی‌شده‌ای تحلیل نشد.",
            ),
      );
    }
    if (inputs.source_files > 0 && inputs.logical_lines < 30) {
      reasons.push(
        t(
          `Only ${inputs.logical_lines} logical lines were analyzed; at least 30 are required for a meaningful score.`,
          `فقط ${num(inputs.logical_lines)} خط منطقی تحلیل شد؛ برای نمرهٔ معنادار حداقل ۳۰ خط لازم است.`,
        ),
      );
    }
    if (!reasons.length) {
      reasons.push(
        t(
          "No enabled category has measurable data in this project.",
          "هیچ دستهٔ فعالی در این پروژه دادهٔ قابل اندازه‌گیری ندارد.",
        ),
      );
    }
    return reasons;
  }
  function healthNotice(h, insuff, partial) {
    if (insuff) {
      const reasons = insufficientReasons(h);
      return box(
        "healthNotice insufficient",
        el("strong", "", t("Insufficient data", "دادهٔ ناکافی")),
        ...reasons.map((r) => el("p", "", r)),
      );
    }
    if (!partial) return null;
    return box(
      "healthNotice partial",
      el("strong", "", t("Provisional score", "نمرهٔ موقت")),
      el(
        "p",
        "",
        t(
          `Analysis was partial (${h.inputs.failed_files} failed or ${s.unknown} unknown comparison(s)). The score is provisional and capped at 94.`,
          `تحلیل کامل نبود (${num(h.inputs.failed_files)} فایل ناموفق یا ${num(s.unknown)} مقایسهٔ نامشخص). نمره موقت است و حداکثر ۹۴ در نظر گرفته می‌شود.`,
        ),
      ),
    );
  }
  function ruleUnitLabel(name) {
    if (fa && unitFa[name]) return unitFa[name];
    return name;
  }
  function ruleLineText(r) {
    if (r.applicable) {
      return `${num(r.findings)} × · ${fmt(r.weighted_findings)} / ${num(r.units)} ${ruleUnitLabel(r.unit_name)} → ${fmt(r.density, 3)} / ${fmt(r.saturation)}`;
    }
    if (fa && r.note) return ruleNoteFa(r.note);
    return r.note || t("not applicable", "قابل اعمال نیست");
  }
  function catRuleList(cat) {
    const list = box("hruleList");
    for (const r of cat.rules) {
      const stateClass = r.applicable ? "" : " off";
      const scoreText = r.score == null ? "n/a" : num(r.score) + "/100";
      list.append(
        box(
          "hrule" + stateClass,
          code(r.rule_id),
          el("span", "", ruleLineText(r)),
          el("b", "", scoreText),
        ),
      );
    }
    return list;
  }
  function catScoreText(sc) {
    if (sc == null) return "n/a";
    return num(sc) + t("/100", "/۱۰۰");
  }
  function catMetaText(cat, sc) {
    if (sc == null) return t("Not scored", "ارزیابی نشد");
    const delta = el("bdi", "scoreDelta", "+" + (fa ? num(cat.contribution) : String(cat.contribution)));
    delta.dir = "ltr";
    const span = el("span", "");
    if (fa) {
      span.append(
        delta,
        document.createTextNode(` امتیاز · وزن ${num(cat.weight)} · ${num(cat.findings)} یافته`),
      );
    } else {
      span.append(
        delta,
        document.createTextNode(` points · weight ${cat.weight} · ${cat.findings} finding(s)`),
      );
    }
    return span;
  }
  function healthCatCard(cat) {
    const sc = cat.applicable && cat.score != null ? cat.score : null;
    const card = box("hcat" + (sc == null ? " na" : ""));
    card.classList.add("level-" + scoreDotClass(sc));
    const gradeClass = cat.grade ? "" : " na";
    const gradeText = sc == null ? "n/a" : cat.grade;
    card.append(
      box(
        "hcatHead",
        box(
          "hcatTitle",
          box("catIcon3d " + cat.category, vlIcon3d(cat.category, 36)),
          el("strong", "", catTitle(cat.category)),
        ),
        box(
          "hcatScore",
          el("b", "", catScoreText(sc)),
          box("miniGrade" + gradeClass, gradeText),
        ),
      ),
      box("hcatMeta", catMetaText(cat, sc)),
    );
    const track = box("hbar");
    const fill = box("hfill");
    fill.style.width = (sc == null ? 0 : sc) + "%";
    track.append(fill);
    card.append(track);
    const det = el(
      "details",
      "hcatWhy",
      el("summary", "", t("Why this score?", "چرا این نمره؟")),
    );
    det.append(el("p", "", catExplain(cat)));
    const sugg = catSuggestions(cat);
    if (sugg.length) {
      const ul = el("ul", "");
      for (const sg of sugg) ul.append(el("li", "", sg));
      det.append(ul);
    }
    det.append(catRuleList(cat));
    card.append(det);
    return card;
  }
  function healthInputs(inputs) {
    const wrap = box("hinputs");
    const rows = [
      [t("Source files", "فایل‌های سورس"), inputs.source_files],
      [t("Logical lines", "خطوط منطقی"), inputs.logical_lines],
      [t("Functions", "توابع"), inputs.functions],
      [
        t("Clone-eligible functions", "توابع واجد شرایط تکرار"),
        inputs.clone_eligible_functions,
      ],
      [
        t("Cycle-capable modules", "ماژول‌های قابل بررسی چرخه"),
        inputs.cycle_capable_modules,
      ],
      [
        t("Measurable dependencies", "وابستگی‌های قابل اندازه‌گیری"),
        inputs.measurable_dependencies,
      ],
      [t("Excluded files", "فایل‌های مستثنا"), inputs.excluded_files],
      [t("Failed files", "فایل‌های ناموفق"), inputs.failed_files],
    ];
    for (const [k, v] of rows) {
      wrap.append(box("hmetric", el("span", "muted", k), el("strong", "", num(v))));
    }
    return wrap;
  }
  function healthFinePrint(h) {
    const noteBox = box("hfine");
    const notes = h.notes || [];
    if (notes.length) {
      const nd = el(
        "details",
        "",
        el("summary", "", t("Scoring notes", "یادداشت‌های نمره‌دهی")),
      );
      const ul = el("ul", "");
      for (const n of notes) ul.append(el("li", "", n));
      nd.append(ul);
      noteBox.append(nd);
    }
    noteBox.append(el("p", "disclaimer", healthDisclaimerText()));
    return noteBox;
  }
  function healthSection() {
    const wrap = identified(el("section", "panel health"), "health");
    if (!health) {
      wrap.append(
        box("heading", el("h2", "", vlIcon3d("health", 32), t("Health score", "امتیاز سلامت"))),
        box("empty", healthMissingText()),
      );
      return wrap;
    }
    const h = health;
    const insuff = h.status === "insufficient";
    const partial = h.status === "partial";
    wrap.append(
      box(
        "heading healthHeading",
        el("h2", "", vlIcon3d("health", 32), t("Health score", "امتیاز سلامت")),
        box(
          "healthTags",
          box("statusChip " + h.status, healthStatusLabel(h)),
          code("health-v" + h.algorithm_version),
        ),
      ),
    );
    const body = box("healthBody");
    body.append(healthScoreBox(h, insuff));
    const main = box("healthMain");
    const notice = healthNotice(h, insuff, partial);
    if (notice) main.append(notice);
    const catGrid = box("hcats");
    for (const cat of h.categories) catGrid.append(healthCatCard(cat));
    main.append(catGrid);
    body.append(main);
    wrap.append(body, healthInputs(h.inputs), healthFinePrint(h));
    return wrap;
  }

  // ---------- Roast engine (mirrors src/roast.rs) ----------

  function isActiveFinding(f) {
    return f.status !== "resolved" && f.status !== "unknown";
  }
  function liveCount(rule) {
    return all.filter((f) => f.rule_id === rule && isActiveFinding(f)).length;
  }
  function roastCounts() {
    return {
      dead: liveCount("DEAD001") + liveCount("DEAD002"),
      duplicates: liveCount("DUP001"),
      complexity: liveCount("CPLX001"),
      unused_deps: liveCount("DEP002"),
      cycles: liveCount("DEP001"),
    };
  }
  function roastScore() {
    if (!health) return null;
    if (health.status === "insufficient") return null;
    return health.score;
  }
  function roastIsInsufficient() {
    if (health) return health.status === "insufficient";
    return c.analyzed === 0 && all.length === 0;
  }
  function dominantRoastCategory(counts, total, score) {
    const pairs = [
      ["dead", counts.dead],
      ["duplicates", counts.duplicates],
      ["complexity", counts.complexity],
      ["cycles", counts.cycles],
      ["unused_deps", counts.unused_deps],
    ];
    const max = Math.max(...pairs.map((x) => x[1]));
    const top = pairs.filter((x) => x[1] === max && max > 0).map((x) => x[0]);
    if (top.length === 1 && max * 100 >= total * 40) return top[0];
    if (score != null && score >= 90) return "high_score";
    return "mixed";
  }
  function contentRoastCategory(counts, total, score) {
    if (total === 0) return "clean";
    if (score != null && score < 60) return "low_score";
    return dominantRoastCategory(counts, total, score);
  }
  function roastContext() {
    const counts = roastCounts();
    const score = roastScore();
    const sourceFiles = health ? health.inputs.source_files : c.analyzed;
    const scoreToken = score == null ? "x" : score;
    const fingerprint = `d${counts.dead}-u${counts.duplicates}-c${counts.complexity}-y${counts.cycles}-p${counts.unused_deps}-s${scoreToken}-f${sourceFiles}`;
    const partial = c.failed > 0 || s.unknown > 0;
    let category;
    if (partial) {
      category = "partial";
    } else if (roastIsInsufficient()) {
      category = "insufficient";
    } else {
      const total =
        counts.dead + counts.duplicates + counts.complexity + counts.unused_deps + counts.cycles;
      category = contentRoastCategory(counts, total, score);
    }
    return { category, fingerprint };
  }
  function makeRoast(lang, seed) {
    const ctx = roastContext();
    const list =
      (roastCatalog && roastCatalog[lang] && roastCatalog[lang][ctx.category]) || [];
    const key = `${ctx.category}|${lang}|${seed}|${ctx.fingerprint}`;
    const idx = list.length ? fnv1a32(key) % list.length : 0;
    return {
      category: ctx.category,
      language: lang,
      seed,
      template_index: idx,
      message: list[idx] || "",
      catalog_version: roastCatalog ? roastCatalog.version : "",
    };
  }
  const roastCatTitle = (k) =>
    ({
      dead: t("Dead code", "کد مرده"),
      duplicates: t("Duplicates", "کد تکراری"),
      complexity: t("Complexity", "پیچیدگی"),
      unused_deps: t("Unused dependencies", "وابستگی‌های بلااستفاده"),
      cycles: t("Dependency cycles", "چرخه‌های وابستگی"),
      low_score: t("Low health score", "نمرهٔ پایین سلامت"),
      high_score: t("High health score", "نمرهٔ بالای سلامت"),
      clean: t("Clean report", "گزارش تمیز"),
      mixed: t("Mixed findings", "یافته‌های متنوع"),
      partial: t("Partial analysis", "تحلیل ناقص"),
      insufficient: t("Insufficient data", "دادهٔ ناکافی"),
    })[k] || k;

  // ---------- Share cards (local canvas + SVG, offline) ----------
  const PALETTES = {
    light: {
      bg: "#FFF8EF",
      panel: "#FFFFFF",
      border: "#F0E2D2",
      ink: "#241B16",
      muted: "#6F625A",
      track: "#F1E3D3",
      accent: "#FF7A21",
      good: "#15803D",
      logoBox: "#241B16",
      logoMark: "#FF7A21",
      plateFill: "#241B16",
      plateText: "#FF7A21",
    },
    dark: {
      bg: "#241B16",
      panel: "#2F251F",
      border: "#3D312A",
      ink: "#FFF8EF",
      muted: "#D6CCC3",
      track: "#3D312A",
      accent: "#FF7A21",
      good: "#4ADE80",
      logoBox: "#FF7A21",
      logoMark: "#241B16",
      plateFill: "#FF7A21",
      plateText: "#241B16",
    },
  };
  function countRules(rules) {
    return all.filter(
      (f) => rules.includes(f.rule_id) && f.status !== "resolved" && f.status !== "unknown",
    ).length;
  }
  function healthCat(cat) {
    if (!health) return null;
    const found = health.categories.find((x) => x.category === cat);
    return found || null;
  }
  function cardCatBase() {
    return [
      { label: t("Dead code", "کد مرده"), count: countRules(["DEAD001", "DEAD002"]), cat: "dead" },
      { label: t("Duplicates", "کد تکراری"), count: countRules(["DUP001"]), cat: "duplicates" },
      { label: t("Complexity", "پیچیدگی"), count: countRules(["CPLX001"]), cat: "complexity" },
      { label: t("Dependencies", "وابستگی‌ها"), count: countRules(["DEP001", "DEP002"]), cat: "deps" },
    ];
  }
  function cardCatScore(entry, insuff) {
    const hc = healthCat(entry.cat);
    if (insuff || !hc || !hc.applicable) return null;
    return hc.score;
  }
  function cardCats(insuff) {
    return cardCatBase().map((x) => ({ ...x, score: cardCatScore(x, insuff) }));
  }
  function cardGradeWord(insuff) {
    if (insuff || !health.grade) return t("Insufficient data", "دادهٔ ناکافی");
    return gradeWord(health.grade);
  }
  function healthField(pick, fallback) {
    if (!health) return fallback;
    return pick(health);
  }
  function cardModel() {
    const insuff = !health || health.status === "insufficient";
    const lang = fa ? "fa" : "en";
    const roastMsg = ui.includeRoast ? makeRoast(lang, ui.roastSeed).message : null;
    return {
      theme: ui.cardTheme,
      size: ui.cardSize,
      fa,
      insuff,
      provisional: healthField((h) => !!h.provisional, false),
      score: insuff ? null : health.score,
      grade: insuff ? null : health.grade,
      gradeWord: cardGradeWord(insuff),
      cats: cardCats(insuff),
      roast: roastMsg,
      project: ui.project.trim(),
      files: healthField((h) => h.inputs.source_files, c.analyzed),
      total: all.filter((f) => f.status !== "resolved" && f.status !== "unknown").length,
      notes: healthField((h) => h.notes || [], []),
      algorithm: healthField((h) => h.algorithm_version, "1.0"),
    };
  }
  function roundRectPath(ctx, x, y, w, h, r) {
    const rr = Math.min(r, w / 2, h / 2);
    ctx.beginPath();
    ctx.moveTo(x + rr, y);
    ctx.arcTo(x + w, y, x + w, y + h, rr);
    ctx.arcTo(x + w, y + h, x, y + h, rr);
    ctx.arcTo(x, y + h, x, y, rr);
    ctx.arcTo(x, y, x + w, y, rr);
    ctx.closePath();
  }
  function fontStr(size, weight, mono) {
    return `${weight} ${size}px ${mono ? "ui-monospace, Consolas, monospace" : "Vazir, Tahoma, sans-serif"}`;
  }
  function drawText(ctx, text, x, y, size, weight, fill, align, mono, rtl) {
    ctx.save();
    ctx.font = fontStr(size, weight, mono);
    ctx.fillStyle = fill;
    ctx.textBaseline = "alphabetic";
    ctx.direction = rtl ? "rtl" : "ltr";
    ctx.textAlign = align;
    ctx.fillText(text, x, y);
    ctx.restore();
  }
  function textWidth(ctx, text, size, weight, mono) {
    ctx.save();
    ctx.font = fontStr(size, weight, mono);
    ctx.direction = "ltr";
    const w = ctx.measureText(text).width;
    ctx.restore();
    return w;
  }
  function truncateToWidth(ctx, text, size, weight, maxW) {
    if (textWidth(ctx, text, size, weight, false) <= maxW) return text;
    let s = text;
    while (s.length > 1 && textWidth(ctx, s + "…", size, weight, false) > maxW)
      s = s.slice(0, -1);
    return s.trimEnd() + "…";
  }
  function wrapLinesFinish(ctx, lines, words, start, size, weight, maxW) {
    let i = start;
    let last = lines.pop() || "";
    while (i < words.length) {
      const cand = last ? last + " " + words[i] : words[i];
      if (textWidth(ctx, cand, size, weight, false) > maxW) break;
      last = cand;
      i++;
    }
    const ellipsisW = textWidth(ctx, "…", size, weight, false);
    lines.push(truncateToWidth(ctx, last, size, weight, maxW - ellipsisW) + "…");
    return lines;
  }
  function wrapLines(ctx, text, size, weight, maxW, maxLines) {
    const words = String(text).trim().split(/\s+/).filter(Boolean);
    if (!words.length) return [];
    const lines = [];
    let cur = "";
    let i = 0;
    while (i < words.length) {
      const cand = cur ? cur + " " + words[i] : words[i];
      if (textWidth(ctx, cand, size, weight, false) <= maxW || !cur) {
        cur = cand;
        i++;
        continue;
      }
      lines.push(cur);
      cur = "";
      if (lines.length === maxLines) return wrapLinesFinish(ctx, lines, words, i, size, weight, maxW);
    }
    if (cur && lines.length < maxLines) lines.push(cur);
    return lines.length ? lines : [""];
  }
  function drawLogoMark(ctx, pal, boxX, top, size) {
    roundRectPath(ctx, boxX, top, size, size, 13);
    ctx.fillStyle = pal.logoBox;
    ctx.fill();
    const s = size / 44;
    const ox = boxX + 8.9 * s,
      oy = top + 9.4 * s,
      k = 1.05 * s;
    ctx.save();
    ctx.strokeStyle = pal.logoMark;
    ctx.lineWidth = 2.6 * s;
    ctx.lineCap = "round";
    ctx.lineJoin = "round";
    ctx.beginPath();
    ctx.moveTo(ox + 2 * k, oy + 5 * k);
    ctx.lineTo(ox + 9 * k, oy + 19 * k);
    ctx.lineTo(ox + 16 * k, oy + 5 * k);
    ctx.moveTo(ox + 14 * k, oy + 19 * k);
    ctx.lineTo(ox + 21 * k, oy + 5 * k);
    ctx.stroke();
    ctx.restore();
  }
  function drawHeader(ctx, m, pal, W, top) {
    const margin = 72;
    const boxX = m.fa ? W - margin - 44 : margin;
    drawLogoMark(ctx, pal, boxX, top, 44);
    if (m.fa) {
      drawText(ctx, "VibeLint", W - margin - 60, top + 25, 30, 700, pal.ink, "right", false, false);
      drawText(ctx, "health-v" + m.algorithm, W - margin - 60, top + 46, 13, 400, pal.muted, "right", true, false);
    } else {
      drawText(ctx, "VibeLint", margin + 60, top + 25, 30, 700, pal.ink, "left", false, false);
      drawText(ctx, "health-v" + m.algorithm, margin + 60, top + 46, 13, 400, pal.muted, "left", true, false);
    }
  }
  function drawRing(ctx, pal, cx, cy, r, stroke, insuff, frac) {
    ctx.save();
    ctx.save();
    ctx.lineWidth = 7;
    ctx.strokeStyle = pal.muted;
    ctx.globalAlpha = .64;
    ctx.setLineDash([1.6, 2*Math.PI*(r+18)/60-1.6]);
    ctx.beginPath();
    ctx.arc(cx, cy, r+18, 0, Math.PI*2);
    ctx.stroke();
    ctx.restore();
    ctx.lineWidth = stroke;
    ctx.lineCap = "round";
    ctx.strokeStyle = pal.track;
    if (insuff) ctx.setLineDash([6, 9]);
    ctx.beginPath();
    ctx.arc(cx, cy, r, 0, Math.PI * 2);
    ctx.stroke();
    ctx.setLineDash([]);
    if (!insuff && frac != null && frac > 0.002) {
      ctx.strokeStyle = pal.accent;
      ctx.beginPath();
      ctx.arc(cx, cy, r, -Math.PI / 2, -Math.PI / 2 + Math.PI * 2 * Math.min(1, frac));
      ctx.stroke();
    }
    ctx.restore();
  }
  function drawScoreNumber(ctx, m, pal, mainX, baseline, bigSize) {
    const num = m.score == null ? "n/a" : String(m.score);
    const numSize = m.score == null ? bigSize * 0.62 : bigSize;
    const unit = "/100";
    const unitSize = Math.max(26, bigSize * 0.22);
    const numW = textWidth(ctx, num, numSize, 700, false);
    const unitW = textWidth(ctx, unit, unitSize, 400, false);
    const gap1 = bigSize * 0.07;
    const gap2 = bigSize * 0.15;
    const color = m.score == null ? pal.muted : pal.ink;
    if (m.fa) {
      drawText(ctx, num, mainX, baseline, numSize, 700, color, "right", false, false);
      const unitRight = mainX - numW - gap1;
      drawText(ctx, unit, unitRight, baseline, unitSize, 400, pal.muted, "right", false, false);
      return unitRight - unitW - gap2;
    }
    drawText(ctx, num, mainX, baseline, numSize, 700, color, "left", false, false);
    const unitLeft = mainX + numW + gap1;
    drawText(ctx, unit, unitLeft, baseline, unitSize, 400, pal.muted, "left", false, false);
    return unitLeft + unitW + gap2;
  }
  function drawGradeMark(ctx, m, pal, plateX, plateY, plate) {
    roundRectPath(ctx, plateX, plateY, plate, plate, plate * 0.24);
    ctx.fillStyle = pal.plateFill;
    ctx.fill();
    const grade = m.grade || "n/a";
    const gSize = grade.length <= 2 ? plate * 0.5 : plate * 0.34;
    drawText(ctx, grade, plateX + plate / 2, plateY + plate / 2 + gSize * 0.36, gSize, 700, pal.plateText, "center", false, false);
    const suffix = m.provisional && !m.insuff ? t(" · provisional", " · موقت") : "";
    const wordColor = m.insuff ? pal.muted : pal.accent;
    drawText(ctx, m.gradeWord + suffix, plateX + plate / 2, plateY + plate + 26, 16, 700, wordColor, "center", false, m.fa);
  }
  function drawScoreRow(ctx, m, pal, mainX, baseline, bigSize, plate) {
    const plateX = drawScoreNumber(ctx, m, pal, mainX, baseline, bigSize) - (m.fa ? plate : 0);
    const plateY = baseline - plate + 4;
    drawGradeMark(ctx, m, pal, plateX, plateY, plate);
    return plateY + plate;
  }
  function drawFooter(ctx, m, pal, W, margin, y) {
    const url = "github.com/zyron-orion/VibeLint";
    const filesText = m.fa
      ? `${m.files} فایل تحلیل‌شده`
      : `${m.files} ${m.files === 1 ? "file" : "files"} analyzed`;
    const size = 14;
    const filesW = textWidth(ctx, filesText, size, 400, false);
    if (m.fa) {
      drawText(ctx, url, W - margin, y, 14, 400, pal.muted, "right", true, false);
      drawText(ctx, filesText, margin, y, size, 400, pal.muted, "left", false, true);
      if (m.project) {
        const maxW = Math.max(120, W - 2 * margin - filesW - 16);
        const name = truncateToWidth(ctx, m.project, size, 700, maxW);
        drawText(ctx, name, margin + filesW + 14, y, size, 700, pal.ink, "left", false, true);
      }
    } else {
      drawText(ctx, url, margin, y, 14, 400, pal.muted, "left", true, false);
      drawText(ctx, filesText, W - margin, y, size, 400, pal.muted, "right", false, false);
      if (m.project) {
        const maxW = Math.max(120, W - 2 * margin - filesW - 16);
        const name = truncateToWidth(ctx, m.project, size, 700, maxW);
        drawText(ctx, name, W - margin - filesW - 14, y, size, 700, pal.ink, "right", false, false);
      }
    }
  }
  function drawRoastPanel(ctx, m, pal, x, y, w, h, size, lineH) {
    if (!m.roast) return;
    roundRectPath(ctx, x, y, w, h, 20);
    ctx.fillStyle = pal.panel;
    ctx.fill();
    ctx.save();
    ctx.lineWidth = 1.5;
    ctx.strokeStyle = pal.border;
    ctx.stroke();
    ctx.restore();
    const lines = wrapLines(ctx, m.roast, size, 400, w - 56, 3);
    const blockH = lines.length * lineH;
    const first = y + (h - blockH) / 2 + size * 0.82;
    lines.forEach((line, i) => {
      if (m.fa) drawText(ctx, line, x + w - 28, first + i * lineH, size, 400, pal.ink, "right", false, true);
      else drawText(ctx, line, x + 28, first + i * lineH, size, 400, pal.ink, "left", false, false);
    });
  }
  function drawBar(ctx, pal, x, y, w, h, info, insuff) {
    roundRectPath(ctx, x, y, w, h, h / 2);
    ctx.fillStyle = pal.track;
    ctx.fill();
    if (insuff || info.score == null) return;
    const fw = Math.max(info.score > 0 ? h : 0, (w * info.score) / 100);
    if (fw > 0) {
      roundRectPath(ctx, x, y, fw, h, h / 2);
      ctx.fillStyle = pal.accent;
      ctx.fill();
    }
  }
  function cardUnderText(m) {
    if (m.insuff) return t("Insufficient data", "دادهٔ ناکافی");
    if (m.provisional) return t("provisional score", "نمرهٔ موقت");
    return t("out of 100", "از ۱۰۰");
  }
  function cardUnderColor(m, pal) {
    if (m.insuff || m.provisional) return pal.accent;
    return pal.muted;
  }
  function cardMetaText(ctx, m, maxW, size) {
    if (m.insuff) {
      const reason = m.notes[0] || t("Not enough analyzable data for a score.", "دادهٔ کافی برای امتیازدهی وجود ندارد.");
      return truncateToWidth(ctx, reason, size, 400, maxW);
    }
    if (m.fa) return `${m.total} یافته در این گزارش`;
    const noun = m.total === 1 ? "finding" : "findings";
    return `${m.total} ${noun} in this report`;
  }
  function drawCenterScore(ctx, m, pal, cx, cy, scoreSize, naSize) {
    if (m.score == null) {
      drawText(ctx, "n/a", cx, cy + 12, naSize, 700, pal.muted, "center", false, false);
      return;
    }
    drawText(ctx, String(m.score), cx, cy + 16, scoreSize, 700, pal.ink, "center", false, false);
  }
  function drawPanelBox(ctx, pal, x, y, w, h, r) {
    roundRectPath(ctx, x, y, w, h, r);
    ctx.fillStyle = pal.panel;
    ctx.fill();
    ctx.save();
    ctx.lineWidth = 1.5;
    ctx.strokeStyle = pal.border;
    ctx.stroke();
    ctx.restore();
  }
  function drawDot(ctx, cx, cy, r, fill) {
    ctx.beginPath();
    ctx.arc(cx, cy, r, 0, Math.PI * 2);
    ctx.fillStyle = fill;
    ctx.fill();
  }
  function catFillColor(m, pal, info) {
    if (m.insuff) return pal.muted;
    if (info.count > 0) return pal.accent;
    return pal.good;
  }
  function drawCatValue(ctx, m, pal, info, x, y, countSize, capSize, dy, align) {
    if (info.score != null && !m.insuff) {
      drawText(ctx, String(info.count), x, y, countSize, 700, pal.ink, align, false, false);
      drawText(ctx, `${t("score", "امتیاز")} ${info.score}/100`, x, y + dy, capSize, 400, pal.muted, align, false, m.fa);
      return;
    }
    drawText(ctx, "–", x, y, countSize, 700, pal.muted, align, false, false);
    drawText(ctx, t("not scored", "ارزیابی نشد"), x, y + dy, capSize, 400, pal.muted, align, false, m.fa);
  }
  function drawScoreLabel(ctx, m, pal, mainX, y, size) {
    const label = faPick(m, "امتیاز سلامت پروژه", "Project health score");
    drawText(ctx, label, mainX, y, size, 400, pal.muted, faPick(m, "right", "left"), false, m.fa);
  }
  function drawSocialCat(ctx, m, pal, panelX, ry, info) {
    const panelW = 438;
    const dotCx = faPick(m, panelX + panelW - 31, panelX + 31);
    drawDot(ctx, dotCx, ry + 13, 4.5, catFillColor(m, pal, info));
    const labelX = faPick(m, panelX + panelW - 44, panelX + 44);
    drawText(ctx, info.label, labelX, ry + 19, 18, 400, pal.ink, faPick(m, "right", "left"), false, m.fa);
    const trackX = faPick(m, panelX + panelW - 28 - 190, panelX + 28);
    drawBar(ctx, pal, trackX, ry + 29, 190, 5, info, m.insuff);
    const countX = faPick(m, panelX + 28, panelX + panelW - 28);
    drawCatValue(ctx, m, pal, info, countX, ry + 22, 24, 11, 16, faPick(m, "left", "right"));
  }
  function drawSocialPanel(ctx, m, pal, panelX, panelY) {
    const panelW = 438;
    const panelH = 502;
    drawPanelBox(ctx, pal, panelX, panelY, panelW, panelH, 28);
    const cx = panelX + panelW / 2;
    const cy = panelY + 132;
    drawRing(ctx, pal, cx, cy, 78, 13, m.insuff, m.score == null ? null : m.score / 100);
    drawCenterScore(ctx, m, pal, cx, cy, 48, 34);
    drawText(ctx, cardUnderText(m), cx, cy + 117, 15, 700, cardUnderColor(m, pal), "center", false, m.fa);
    m.cats.forEach((info, i) => drawSocialCat(ctx, m, pal, panelX, panelY + 292 + i * 48, info));
  }
  function drawSocial(ctx, m, pal) {
    const W = 1200;
    const margin = 72;
    const mainW = 580;
    const mainX = faPick(m, W - margin, margin);
    const boxX = faPick(m, mainX - mainW, mainX);
    const panelX = faPick(m, margin, W - margin - 438);
    drawHeader(ctx, m, pal, W, 44);
    drawScoreLabel(ctx, m, pal, mainX, 172, 18);
    const pBottom = drawScoreRow(ctx, m, pal, mainX, 318, 150, 84);
    const meta = cardMetaText(ctx, m, mainW, 15);
    drawText(ctx, meta, mainX, pBottom + 52, 15, 400, pal.muted, faPick(m, "right", "left"), false, m.fa);
    drawRoastPanel(ctx, m, pal, boxX, 394, mainW, 118, 21, 30);
    drawFooter(ctx, m, pal, W, margin, 596);
    drawSocialPanel(ctx, m, pal, panelX, 64);
  }
  function drawSquareCell(ctx, m, pal, cellX, cellY, cellW, cellH, info) {
    drawPanelBox(ctx, pal, cellX, cellY, cellW, cellH, 24);
    const labelX = faPick(m, cellX + cellW - 28, cellX + 28);
    const countX = faPick(m, cellX + 28, cellX + cellW - 28);
    const dotCx = faPick(m, cellX + cellW - 33, cellX + 32);
    drawDot(ctx, dotCx, cellY + 36, 5, catFillColor(m, pal, info));
    drawText(ctx, info.label, labelX + faPick(m, -12, 12), cellY + 43, 21, 400, pal.ink, faPick(m, "right", "left"), false, m.fa);
    drawCatValue(ctx, m, pal, info, countX, cellY + 58, 42, 13, 22, faPick(m, "left", "right"));
    drawBar(ctx, pal, cellX + 28, cellY + cellH - 34, cellW - 56, 6, info, m.insuff);
  }
  function drawSquareGrid(ctx, m, pal, margin, gridTop, cellH, gapY) {
    const W = 1080;
    const gapX = 24;
    const cellW = (W - 2 * margin - gapX) / 2;
    m.cats.forEach((info, i) => {
      const col = i % 2;
      const row = Math.floor(i / 2);
      const cellX = faPick(m, W - margin - cellW - col * (cellW + gapX), margin + col * (cellW + gapX));
      const cellY = gridTop + row * (cellH + gapY);
      drawSquareCell(ctx, m, pal, cellX, cellY, cellW, cellH, info);
    });
  }
  function squareGridMetrics(m, pal, ctx, W, margin) {
    if (!m.roast) return [530, 178, 28, 1008];
    drawRoastPanel(ctx, m, pal, margin, 508, W - 2 * margin, 132, 22, 31);
    return [664, 150, 22, 1032];
  }
  function drawSquareRing(ctx, m, pal, rcx, rcy) {
    drawRing(ctx, pal, rcx, rcy, 82, 13, m.insuff, m.score == null ? null : m.score / 100);
    drawCenterScore(ctx, m, pal, rcx, rcy, 46, 32);
    drawText(ctx, cardUnderText(m), rcx, rcy + 114, 15, 700, cardUnderColor(m, pal), "center", false, m.fa);
  }
  function drawSquare(ctx, m, pal) {
    const W = 1080;
    const margin = 72;
    const mainX = faPick(m, W - margin, margin);
    drawHeader(ctx, m, pal, W, 64);
    drawScoreLabel(ctx, m, pal, mainX, 214, 19);
    const pBottom = drawScoreRow(ctx, m, pal, mainX, 396, 170, 96);
    drawSquareRing(ctx, m, pal, faPick(m, margin + 100, W - margin - 100), 306);
    const metaY = Math.max(pBottom + 64, 486);
    const meta = cardMetaText(ctx, m, W - 2 * margin, 16);
    drawText(ctx, meta, mainX, metaY, 16, 400, pal.muted, faPick(m, "right", "left"), false, m.fa);
    const [gridTop, cellH, gapY, footerY] = squareGridMetrics(m, pal, ctx, W, margin);
    drawSquareGrid(ctx, m, pal, margin, gridTop, cellH, gapY);
    drawFooter(ctx, m, pal, W, margin, footerY);
  }
  function contours(m, W, H, ctx) {
    const flip = m.fa ? -1 : 1, dx = m.fa ? W : 0;
    const transform = [flip * W / 1200, 0, 0, H / 630, dx, 0];
    let out = "";
    if (ctx) {
      ctx.save();
      ctx.transform(...transform);
      ctx.strokeStyle = "#FF7926";
      ctx.lineWidth = 2;
    }
    for (let i = 0; i < 48; ++i) {
      const d = `M${400+i*14} -12 C${818+i*9} ${376-i*8} ${300+i*5} 260 ${525+i*9} 364 S${910-i*4} 345 1240 ${380+i*3}`;
      const opacity = (0.12 + i * 0.014) * (W === H ? 0.28 : 1);
      if (ctx) {
        ctx.globalAlpha = opacity;
        ctx.stroke(new Path2D(d));
      } else out += `<path d="${d}" stroke-opacity="${opacity.toFixed(3)}"/>`;
    }
    if (ctx) ctx.restore();
    return `<g transform="matrix(${transform.join(" ")})" fill="none" stroke="#FF7926" stroke-width="2">${out}</g>`;
  }
  function drawCard(canvas, m) {
    const W = m.size === "square" ? 1080 : 1200,
      H = m.size === "square" ? 1080 : 630;
    if (canvas.width !== W) canvas.width = W;
    if (canvas.height !== H) canvas.height = H;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    const pal = PALETTES[m.theme];
    ctx.save();
    ctx.clearRect(0, 0, W, H);
    ctx.fillStyle = pal.bg;
    ctx.fillRect(0, 0, W, H);
    contours(m, W, H, ctx);
    if (m.size === "square") drawSquare(ctx, m, pal);
    else drawSocial(ctx, m, pal);
    ctx.restore();
    canvas.style.aspectRatio = W + " / " + H;
  }
  function escXml(s) {
    return String(s).replace(/[&<>"']/g, (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&apos;" })[c]);
  }
  function embeddedFontCss() {
    try {
      for (const sheet of document.styleSheets) {
        let rules;
        try {
          rules = sheet.cssRules;
        } catch {
          continue;
        }
        for (const rule of rules) {
          if (rule.type === 5 && /Vazir/i.test(rule.style.fontFamily || "")) {
            return rule.cssText.replace(/font-family:\s*Vazir/i, "font-family:Vazirmatn");
          }
        }
      }
    } catch {}
    return "";
  }
  function svgText(x, y, size, weight, fill, anchor, mono, content, rtl) {
    const family = mono ? "ui-monospace,Consolas,monospace" : "Vazirmatn,Vazir,Tahoma,sans-serif";
    const dir = rtl ? ' direction="rtl"' : "";
    return `<text x="${x.toFixed(1)}" y="${y.toFixed(1)}" font-family="${family}" font-size="${size}" font-weight="${weight}" fill="${fill}" text-anchor="${anchor}"${dir}>${escXml(content)}</text>`;
  }
  function svgEst(s, size, mono) {
    const factor = mono ? 0.6 : 0.55;
    return [...String(s)].length * size * factor;
  }
  function svgTrunc(s, size, maxW) {
    if (svgEst(s, size, false) <= maxW) return s;
    const chars = [...s];
    while (chars.length > 1 && svgEst(chars.join("") + "…", size, false) > maxW) chars.pop();
    return chars.join("").trimEnd() + "…";
  }
  function svgWrapOverflow(lines, words, start, size, maxW) {
    let last = lines.pop() || "";
    let i = start;
    while (i < words.length && svgEst(last + " " + words[i], size, false) <= maxW) {
      last += " " + words[i];
      i++;
    }
    lines.push(svgTrunc(last, size, maxW));
    return lines;
  }
  function svgWrap(text, size, maxW, maxL) {
    const words = String(text).trim().split(/\s+/).filter(Boolean);
    const lines = [];
    let cur = "";
    let i = 0;
    while (i < words.length) {
      const cand = cur ? cur + " " + words[i] : words[i];
      if (svgEst(cand, size, false) <= maxW || !cur) {
        cur = cand;
        i++;
        continue;
      }
      lines.push(cur);
      cur = "";
      if (lines.length === maxL) return svgWrapOverflow(lines, words, i, size, maxW);
    }
    if (cur && lines.length < maxL) lines.push(cur);
    return lines.length ? lines : [""];
  }
  function svgHeader(m, W, top, pal) {
    const boxX = faPick(m, W - 72 - 44, 72);
    const tx = faPick(m, W - 72 - 60, 132);
    const anchor = faPick(m, "end", "start");
    const mark = `<rect x="${boxX}" y="${top}" width="44" height="44" rx="13" fill="${pal.logoBox}"/><path d="M2 5l7 14L16 5M14 19l7-14" transform="translate(${(boxX + 8.9).toFixed(2)}, ${(top + 9.4).toFixed(2)}) scale(1.05)" fill="none" stroke="${pal.logoMark}" stroke-width="2.6" stroke-linecap="round" stroke-linejoin="round"/>`;
    return (
      mark +
      svgText(tx, top + 25, 30, 700, pal.ink, anchor, false, "VibeLint") +
      svgText(tx, top + 46, 13, 400, pal.muted, anchor, true, "health-v" + m.algorithm)
    );
  }
  function svgRing(m, cx, cy, r, sw, pal) {
    const ticks = `<circle cx="${cx}" cy="${cy}" r="${r+18}" fill="none" stroke="${pal.muted}" stroke-opacity=".64" stroke-width="7" stroke-dasharray="1.6 ${2*Math.PI*(r+18)/60-1.6}"/>`;
    const track = `<circle cx="${cx}" cy="${cy}" r="${r}" fill="none" stroke="${pal.track}" stroke-width="${sw}"`;
    if (m.insuff) return ticks + track + ' stroke-dasharray="6 9" stroke-linecap="round"/>';
    const base = ticks + track + "/>";
    if (!m.score) return base;
    const circ = 2 * Math.PI * r;
    return base + `<circle cx="${cx}" cy="${cy}" r="${r}" fill="none" stroke="${pal.accent}" stroke-width="${sw}" stroke-linecap="round" stroke-dasharray="${circ*m.score/100} ${circ}" transform="rotate(-90 ${cx} ${cy})"/>`;
  }
  function svgScoreNumber(m, mainX, baseline, big, plate, pal) {
    const num = m.score == null ? "n/a" : String(m.score);
    const ns = m.score == null ? big * 0.62 : big;
    const nw = svgEst(num, ns, false);
    const unit = "/100";
    const us = Math.max(26, big * 0.22);
    const uw = svgEst(unit, us, true);
    const gap1 = big * 0.07;
    const gap2 = big * 0.15;
    const color = m.score == null ? pal.muted : pal.ink;
    if (m.fa) {
      const ur = mainX - nw - gap1;
      return {
        svg:
          svgText(mainX, baseline, ns, 700, color, "end", false, num) +
          svgText(ur, baseline, us, 400, pal.muted, "end", true, unit),
        plateX: ur - uw - gap2 - plate,
      };
    }
    const ul = mainX + nw + gap1;
    return {
      svg:
        svgText(mainX, baseline, ns, 700, color, "start", false, num) +
        svgText(ul, baseline, us, 400, pal.muted, "start", true, unit),
      plateX: ul + uw + gap2,
    };
  }
  function svgGradePlate(m, plateX, plateY, plate, pal) {
    const grade = m.grade || "n/a";
    const gs = grade.length <= 2 ? plate * 0.5 : plate * 0.34;
    const rect = `<rect x="${plateX.toFixed(1)}" y="${plateY.toFixed(1)}" width="${plate}" height="${plate}" rx="${(plate * 0.24).toFixed(1)}" fill="${pal.plateFill}"/>`;
    const gradeText = svgText(plateX + plate / 2, plateY + plate / 2 + gs * 0.36, gs, 700, pal.plateText, "middle", false, grade);
    const suffix = m.provisional && !m.insuff ? faPick(m, " · موقت", " · provisional") : "";
    const word = svgText(plateX + plate / 2, plateY + plate + 26, 16, 700, m.insuff ? pal.muted : pal.accent, "middle", false, m.gradeWord + suffix, m.fa);
    return rect + gradeText + word;
  }
  function svgScoreRow(m, mainX, baseline, big, plate, pal) {
    const head = svgScoreNumber(m, mainX, baseline, big, plate, pal);
    const py = baseline - plate + 4;
    return { svg: head.svg + svgGradePlate(m, head.plateX, py, plate, pal), bottom: py + plate };
  }
  function svgFooter(m, y, W, pal) {
    const filesText = m.fa
      ? `${m.files} فایل تحلیل‌شده`
      : `${m.files} ${m.files === 1 ? "file" : "files"} analyzed`;
    const fw = svgEst(filesText, 14, false);
    const url = "github.com/zyron-orion/VibeLint";
    const nameMax = Math.max(120, W - 144 - fw - 16);
    const name = m.project ? svgTrunc(m.project, 14, nameMax) : "";
    if (m.fa) {
      let out =
        svgText(W - 72, y, 14, 400, pal.muted, "end", true, url) +
        svgText(72, y, 14, 400, pal.muted, "start", false, filesText, true);
      if (name) out += svgText(86 + fw, y, 14, 700, pal.ink, "start", false, name, true);
      return out;
    }
    let out =
      svgText(72, y, 14, 400, pal.muted, "start", true, url) +
      svgText(W - 72, y, 14, 400, pal.muted, "end", false, filesText);
    if (name) out += svgText(W - 86 - fw, y, 14, 700, pal.ink, "end", false, name);
    return out;
  }
  function svgRoastLine(m, x, y, w, size, pal, line) {
    if (m.fa) return svgText(x + w - 28, y, size, 400, pal.ink, "end", false, line, true);
    return svgText(x + 28, y, size, 400, pal.ink, "start", false, line);
  }
  function svgRoastPanel(m, x, y, w, h, size, lh, pal) {
    if (!m.roast) return "";
    let out = `<rect x="${x}" y="${y}" width="${w}" height="${h}" rx="20" fill="${pal.panel}" stroke="${pal.border}" stroke-width="1.5"/>`;
    const lines = svgWrap(m.roast, size, w - 56, 3);
    const first = y + (h - lines.length * lh) / 2 + size * 0.82;
    lines.forEach((line, i) => {
      out += svgRoastLine(m, x, first + i * lh, w, size, pal, line);
    });
    return out;
  }
  function svgUnderText(m) {
    if (m.insuff) return faPick(m, "دادهٔ ناکافی", "Insufficient data");
    if (m.provisional) return faPick(m, "نمرهٔ موقت", "provisional score");
    return faPick(m, "از ۱۰۰", "out of 100");
  }
  function svgMetaText(m, W) {
    const square = m.size === "square";
    if (m.insuff) {
      const reason = m.notes[0] || faPick(m, "دادهٔ کافی برای امتیازدهی وجود ندارد.", "Not enough analyzable data for a score.");
      const size = square ? 16 : 15;
      const maxW = square ? W - 144 : 580;
      return svgTrunc(reason, size, maxW);
    }
    if (m.fa) return `${m.total} یافته در این گزارش`;
    const noun = m.total === 1 ? "finding" : "findings";
    return `${m.total} ${noun} in this report`;
  }
  function svgCenterScore(m, cx, cy, scoreSize, naSize, pal) {
    if (m.score == null) return svgText(cx, cy + 12, naSize, 700, pal.muted, "middle", false, "n/a");
    return svgText(cx, cy + 16, scoreSize, 700, pal.ink, "middle", false, String(m.score));
  }
  function svgCatValue(m, info, x, y, countSize, capSize, dy, anchor, pal) {
    if (!m.insuff && info.score != null) {
      const noun = m.fa ? "امتیاز" : "score";
      return (
        svgText(x, y, countSize, 700, pal.ink, anchor, false, String(info.count)) +
        svgText(x, y + dy, capSize, 400, pal.muted, anchor, false, `${noun} ${info.score}/100`, m.fa)
      );
    }
    return (
      svgText(x, y, countSize, 700, pal.muted, anchor, false, "–") +
      svgText(x, y + dy, capSize, 400, pal.muted, anchor, false, faPick(m, "ارزیابی نشد", "not scored"), m.fa)
    );
  }
  function svgSocialBar(m, info, bx, ry, pal) {
    let out = `<rect x="${bx}" y="${ry}" width="190" height="5" rx="2.5" fill="${pal.track}"/>`;
    if (m.insuff || info.score == null) return out;
    const fw = Math.max(info.score > 0 ? 5 : 0, 1.9 * info.score);
    if (fw > 0) out += `<rect x="${bx}" y="${ry}" width="${fw.toFixed(1)}" height="5" rx="2.5" fill="${pal.accent}"/>`;
    return out;
  }
  function svgSocialCat(m, info, i, panelX, panelY, pal) {
    const ry = panelY + 292 + i * 48;
    const dot = faPick(m, panelX + 438 - 31, panelX + 31);
    const lx = faPick(m, panelX + 438 - 44, panelX + 44);
    const bx = faPick(m, panelX + 438 - 28 - 190, panelX + 28);
    const countX = faPick(m, panelX + 28, panelX + 438 - 28);
    return (
      `<circle cx="${dot}" cy="${ry + 13}" r="4.5" fill="${catFillColor(m, pal, info)}"/>` +
      svgText(lx, ry + 19, 18, 400, pal.ink, faPick(m, "end", "start"), false, info.label, m.fa) +
      svgSocialBar(m, info, bx, ry + 29, pal) +
      svgCatValue(m, info, countX, ry + 22, 24, 11, 16, faPick(m, "start", "end"), pal)
    );
  }
  function svgSocial(m, W, pal) {
    const panelX = faPick(m, 72, W - 72 - 438);
    const panelY = 64;
    const mainX = faPick(m, W - 72, 72);
    const boxX = faPick(m, mainX - 580, mainX);
    const anchor = faPick(m, "end", "start");
    const sr = svgScoreRow(m, mainX, 318, 150, 84, pal);
    let out = svgHeader(m, W, 44, pal);
    out += svgText(mainX, 172, 18, 400, pal.muted, anchor, false, faPick(m, "امتیاز سلامت پروژه", "Project health score"), m.fa);
    out += sr.svg;
    out += svgText(mainX, sr.bottom + 52, 15, 400, pal.muted, anchor, false, svgMetaText(m, W), m.fa);
    out += svgRoastPanel(m, boxX, 394, 580, 118, 21, 30, pal);
    out += svgFooter(m, 596, W, pal);
    out += `<rect x="${panelX}" y="${panelY}" width="438" height="502" rx="28" fill="${pal.panel}" stroke="${pal.border}" stroke-width="1.5"/>`;
    const cx = panelX + 219;
    const cy = panelY + 132;
    out += svgRing(m, cx, cy, 78, 13, pal);
    out += svgCenterScore(m, cx, cy, 48, 34, pal);
    out += svgText(cx, cy + 117, 15, 700, cardUnderColor(m, pal), "middle", false, svgUnderText(m), m.fa);
    m.cats.forEach((info, i) => {
      out += svgSocialCat(m, info, i, panelX, panelY, pal);
    });
    return out;
  }
  function svgSquareBar(m, info, cellX, cellY, layout, pal) {
    const bx = cellX + 28;
    const bw = layout.cellW - 56;
    const by = cellY + layout.cellH - 34;
    let out = `<rect x="${bx}" y="${by}" width="${bw}" height="6" rx="3" fill="${pal.track}"/>`;
    if (m.insuff || info.score == null) return out;
    const fw = Math.max(info.score > 0 ? 6 : 0, (bw * info.score) / 100);
    if (fw > 0) out += `<rect x="${bx}" y="${by}" width="${fw.toFixed(1)}" height="6" rx="3" fill="${pal.accent}"/>`;
    return out;
  }
  function svgSquareCell(m, info, i, layout, pal) {
    const col = i % 2;
    const row = Math.floor(i / 2);
    const cellX = faPick(m, 1080 - 72 - layout.cellW - col * (layout.cellW + 24), 72 + col * (layout.cellW + 24));
    const cellY = layout.gridTop + row * (layout.cellH + layout.gapY);
    const lx = faPick(m, cellX + layout.cellW - 28, cellX + 28);
    const nX = faPick(m, cellX + 28, cellX + layout.cellW - 28);
    const dCx = faPick(m, cellX + layout.cellW - 33, cellX + 32);
    return (
      `<rect x="${cellX}" y="${cellY}" width="${layout.cellW}" height="${layout.cellH}" rx="24" fill="${pal.panel}" stroke="${pal.border}" stroke-width="1.5"/>` +
      `<circle cx="${dCx}" cy="${cellY + 36}" r="5" fill="${catFillColor(m, pal, info)}"/>` +
      svgText(lx + faPick(m, -12, 12), cellY + 43, 21, 400, pal.ink, faPick(m, "end", "start"), false, info.label, m.fa) +
      svgCatValue(m, info, nX, cellY + 58, 42, 13, 22, faPick(m, "start", "end"), pal) +
      svgSquareBar(m, info, cellX, cellY, layout, pal)
    );
  }
  function svgSquare(m, W, pal) {
    const mainX = faPick(m, W - 72, 72);
    const anchor = faPick(m, "end", "start");
    const sr = svgScoreRow(m, mainX, 396, 170, 96, pal);
    const rcx = faPick(m, 172, W - 172);
    let out = svgHeader(m, W, 64, pal);
    out += svgText(mainX, 214, 19, 400, pal.muted, anchor, false, faPick(m, "امتیاز سلامت پروژه", "Project health score"), m.fa);
    out += sr.svg;
    out += svgRing(m, rcx, 306, 82, 13, pal);
    out += svgCenterScore(m, rcx, 306, 46, 32, pal);
    out += svgText(rcx, 420, 15, 700, cardUnderColor(m, pal), "middle", false, svgUnderText(m), m.fa);
    out += svgText(mainX, Math.max(sr.bottom + 64, 486), 16, 400, pal.muted, anchor, false, svgMetaText(m, W), m.fa);
    const hasRoast = !!m.roast;
    const layout = {
      gridTop: hasRoast ? 664 : 530,
      cellH: hasRoast ? 150 : 178,
      gapY: hasRoast ? 22 : 28,
      cellW: (W - 144 - 24) / 2,
    };
    if (hasRoast) out += svgRoastPanel(m, 72, 508, W - 144, 132, 22, 31, pal);
    m.cats.forEach((info, i) => {
      out += svgSquareCell(m, info, i, layout, pal);
    });
    out += svgFooter(m, hasRoast ? 1032 : 1008, W, pal);
    return out;
  }
  function buildCardSvg(m) {
    const square = m.size === "square";
    const W = square ? 1080 : 1200;
    const H = square ? 1080 : 630;
    const pal = PALETTES[m.theme];
    const body = square ? svgSquare(m, W, pal) : svgSocial(m, W, pal);
    const title =
      m.score != null
        ? `VibeLint health card: ${m.score}/100 (grade ${m.grade})`
        : "VibeLint health card: insufficient data";
    const fontCss = embeddedFontCss();
    const style = fontCss ? `<style>${fontCss}</style>` : "";
    return `<?xml version="1.0" encoding="UTF-8"?>\n<svg xmlns="http://www.w3.org/2000/svg" width="${W}" height="${H}" viewBox="0 0 ${W} ${H}" role="img" aria-label="${escXml(title)}"><title>${escXml(title)}</title>${style}<rect width="${W}" height="${H}" fill="${pal.bg}"/>${contours(m,W,H)}${body}</svg>\n`;
  }
  function saveBlob(blob, name) {
    if (!blob) return;
    const a = el("a");
    const url = URL.createObjectURL(blob);
    a.href = url;
    a.download = name;
    document.body.append(a);
    a.click();
    a.remove();
    setTimeout(() => URL.revokeObjectURL(url), 1500);
  }
  function downloadCardPng() {
    const canvas = $("card-preview");
    if (!canvas) return;
    if (canvas.toBlob)
      canvas.toBlob((blob) => saveBlob(blob, "vibelint-card-" + ui.cardSize + ".png"), "image/png");
    else {
      const a = el("a");
      a.href = canvas.toDataURL("image/png");
      a.download = "vibelint-card-" + ui.cardSize + ".png";
      a.click();
    }
  }
  function downloadCardSvg() {
    const svg = buildCardSvg(cardModel());
    saveBlob(new Blob([svg], { type: "image/svg+xml;charset=utf-8" }), "vibelint-card-" + ui.cardSize + ".svg");
  }
  function refreshPreview() {
    const canvas = $("card-preview");
    if (canvas) drawCard(canvas, cardModel());
    const label = $("card-preview");
    if (label)
      label.setAttribute(
        "aria-label",
        t(
          "Shareable result card preview. Use the download buttons to save it as PNG or SVG.",
          "پیش‌نمایش کارت اشتراکی. با دکمه‌های دانلود آن را به صورت PNG یا SVG ذخیره کنید.",
        ),
      );
  }
  function studioSection() {
    const wrap = identified(el("section", "studio"), "studio");
    const head = box(
      "studioHead",
      el("h2", "", vlIcon3d("share", 30), t("Shareable result card", "کارت نتیجهٔ قابل اشتراک")),
      el(
        "p",
        "muted",
        t(
          "Generated on this device. No source code, paths, or usernames are included. The project name stays empty unless you type one.",
          "روی همین دستگاه ساخته می‌شود. هیچ کد سورس، مسیر یا نام کاربری در آن نیست. نام پروژه تا وقتی خودتان وارد نکنید خالی می‌ماند.",
        ),
      ),
    );
    const grid = box("studioGrid");
    const previewCard = box("previewCard");
    const canvas = identified(el("canvas", "cardCanvas"), "card-preview");
    canvas.setAttribute("role", "img");
    previewCard.append(canvas);
    grid.append(previewCard);

    const panel = box("card studioControls");
    const fields = box("studioFields");
    const themeSel = identified(el("select"), "card-theme");
    themeSel.setAttribute("aria-label", t("Card theme", "تم کارت"));
    for (const [v, name] of [
      ["light", t("Light / Cream", "روشن / کرم")],
      ["dark", t("Dark / Chocolate", "تیره / شکلاتی")],
    ])
      themeSel.add(new Option(name, v, false, ui.cardTheme === v));
    themeSel.onchange = () => {
      ui.cardTheme = themeSel.value;
      refreshPreview();
    };
    const sizeSel = identified(el("select"), "card-size");
    sizeSel.setAttribute("aria-label", t("Card size", "اندازهٔ کارت"));
    for (const [v, name] of [
      ["social", t("Social · 1200×630", "اجتماعی · ۱۲۰۰×۶۳۰")],
      ["square", t("Square · 1080×1080", "مربع · ۱۰۸۰×۱۰۸۰")],
    ])
      sizeSel.add(new Option(name, v, false, ui.cardSize === v));
    sizeSel.onchange = () => {
      ui.cardSize = sizeSel.value;
      refreshPreview();
    };
    fields.append(
      el("label", "field", el("span", "", t("Theme", "تم")), themeSel),
      el("label", "field", el("span", "", t("Size", "اندازه")), sizeSel),
    );
    const projectInput = identified(el("input"), "card-project");
    projectInput.type = "text";
    projectInput.maxLength = 60;
    projectInput.value = ui.project;
    projectInput.placeholder = t("Empty by default", "به‌صورت پیش‌فرض خالی");
    projectInput.dir = "auto";
    projectInput.oninput = () => {
      ui.project = projectInput.value;
      refreshPreview();
    };
    fields.append(
      el("label", "field wide", el("span", "", t("Project name (optional)", "نام پروژه (اختیاری)")), projectInput),
    );
    const roastToggle = identified(el("input"), "card-roast");
    roastToggle.type = "checkbox";
    roastToggle.checked = ui.includeRoast;
    roastToggle.onchange = () => {
      ui.includeRoast = roastToggle.checked;
      refreshPreview();
    };
    fields.append(
      el("label", "checkField", roastToggle, el("span", "", t("Include a roast message on the card", "پیام رست روی کارت بیاید"))),
    );
    panel.append(fields);
    panel.append(
      box(
        "studioActions",
        btn("action primary", downloadCardPng, icon("save"), t("Download PNG", "دانلود PNG")),
        btn("action", downloadCardSvg, icon("save"), t("Download SVG", "دانلود SVG")),
      ),
    );
    grid.append(panel);
    wrap.append(head, grid);
    return wrap;
  }
  function roastSection() {
    const rc = identified(el("section", "card roastCard"), "roast-card");
    rc.append(
      el("h2", "", vlIcon3d("roast", 30), t("Roast My Code", "رست کد")),
      el(
        "p",
        "muted",
        t(
          "Template-based humor from this report only. Works offline, never mocks partial or empty scans.",
          "شوخی قالبی فقط بر اساس همین گزارش. کاملاً آفلاین است و اسکن ناقص یا خالی را مسخره نمی‌کند.",
        ),
      ),
    );
    const body = box("roastBody");
    const out = identified(box("roastOut"), "roast-out");
    out.setAttribute("aria-live", "polite");
    const actions = identified(box("roastActions"), "roast-actions");
    body.append(out, actions);
    rc.append(body);
    return rc;
  }
  function paintRoast() {
    const out = $("roast-out");
    const actions = $("roast-actions");
    if (!out || !actions) return;
    out.replaceChildren();
    actions.replaceChildren();
    if (!ui.roastShown) {
      const b = btn(
        "action primary roastBtn",
        () => {
          ui.roastShown = true;
          paintRoast();
          refreshPreview();
          $("roast-again")?.focus({ preventScroll: true });
        },
        t("Roast My Code", "رست کد"),
      );
      b.id = "roast-start";
      actions.append(b);
      return;
    }
    const r = makeRoast(fa ? "fa" : "en", ui.roastSeed);
    out.append(box("roastCat", roastCatTitle(r.category)));
    out.append(el("blockquote", "roastText", r.message));
    const again = btn(
      "action",
      () => {
        ui.roastSeed = (ui.roastSeed + 1) >>> 0;
        paintRoast();
        refreshPreview();
        $("roast-again")?.focus({ preventScroll: true });
      },
      icon("refresh"),
      t("Another roast", "یکی دیگه"),
    );
    again.id = "roast-again";
    actions.append(again);
  }

  // ---------- Existing dashboard ----------
  function overview() {
    const stats = [
      [t("Findings", "یافته‌ها"), all.length, "fail", "warning"],
      [t("Files analyzed", "فایل‌های تحلیل‌شده"), c.analyzed, "files", "files"],
      [t("Excluded", "فایل‌های مستثنا"), c.excluded, "skip", "skipped"],
      [
        t("Failed files", "خطا در تحلیل"),
        c.failed,
        c.failed ? "fail" : "check",
        c.failed ? "warning" : "ok",
      ],
    ];
    const strip = box("stats");
    for (const [title, value, i, k3d] of stats)
      strip.append(
        box(
          "metric",
          box("glyph glyph3d " + i, vlIcon3d(k3d, 38)),
          box("", el("span", "muted", title), el("strong", "", num(value))),
        ),
      );
    return strip;
  }
  function count(fn) {
    const m = new Map();
    for (const f of all) {
      let k = fn(f);
      m.set(k, (m.get(k) || 0) + 1);
    }
    return [...m].sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]));
  }
  function pick(key, v) {
    filters[key] = filters[key] === v ? "" : v;
    page = 1;
    render();
  }
  function severityLegend(legend, stops) {
    let start = 0;
    for (const [i, k] of sev.entries()) {
      const n = all.filter((f) => f.severity === k).length;
      if (i === 3 && !n) continue;
      const dot = el("i", "dot");
      dot.style.background = colors[i];
      const pct = num(Math.round((100 * n) / all.length)) + t("%", "٪");
      const b = toggle(
        btn("legendRow", () => pick("severity", k), dot, label(k), el("span", "pct", pct), el("b", "", num(n))),
        filters.severity === k,
      );
      b.disabled = !n;
      legend.append(b);
      if (!n) continue;
      const end = start + (n * 360) / all.length;
      const gap = n === all.length ? 0 : Math.min(2, (end - start) / 4);
      stops.push(colors[i] + " " + start + "deg " + (end - gap) + "deg", "#fff 0 " + end + "deg");
      start = end;
    }
    return stops;
  }
  function severityCard() {
    const ring = box("ring", box("hole", el("strong", "", num(all.length)), t("Total", "مجموع")));
    const legend = box("legend");
    const stops = severityLegend(legend, []);
    if (stops.length) ring.style.background = "conic-gradient(" + stops.join(",") + ")";
    return box(
      "card",
      el("h2", "", vlIcon3d("pie", 30), t("Severity distribution", "شدت یافته‌ها")),
      box("distribution", ring, legend),
    );
  }
  function barCard(key, title, rows) {
    const file = key === "file";
    const card = box("card", el("h2", "", vlIcon3d(file ? "files" : "bars", 30), title));
    for (const [k, n] of rows) {
      const name = file ? box("filename", icon("files"), code(k.split("/").pop())) : el("span", "", label(k));
      const fill = box("fill");
      fill.style.width = (100 * n) / all.length + "%";
      const b = toggle(
        btn("bar-row", () => pick(key, k), name, box("track", fill), el("b", "", num(n))),
        filters[key] === k,
      );
      b.title = k + " · " + num(Math.round((n * 100) / all.length)) + t("%", "٪");
      if (file) {
        b.setAttribute("aria-label", k + " · " + num(n));
        const dir = k.split("/").slice(0, -1).join("/") || ".";
        b.querySelector(".track").replaceWith(code(dir));
      }
      card.append(b);
    }
    return card;
  }
  function charts() {
    const area = box("charts");
    area.append(severityCard());
    area.append(barCard("rule_id", t("Findings by rule", "یافته‌ها به تفکیک قانون"), count((f) => f.rule_id)));
    area.append(barCard("file", t("Top files", "فایل‌ها با بیشترین یافته"), count(path).slice(0, 5)));
    return area;
  }
  const FA_DESCRIBERS = {
    DEAD001: (f, symbol) => "از نقطه‌های ورود، مسیری به " + (symbol || "این ماژول") + " پیدا نشد.",
    DEAD002: (f, symbol) => "برای " + (symbol || "این تابع") + " ارجاعی در محدودهٔ بررسی پیدا نشد.",
    DEP001: () => "بین بخش‌های پروژه چرخهٔ وابستگی وجود دارد.",
    DEP002: (f, symbol) => "استفاده‌ای از وابستگی " + symbol + " پیدا نشد.",
    DUP001: (f) => "ساختار این کد در " + num(1 + f.related_locations.length) + " محل مشابه است.",
    CPLX001: (f, symbol) => "پیچیدگی تابع " + symbol + " از حد تعیین‌شده بیشتر است.",
  };
  function describe(f) {
    if (!fa) return f.message;
    const names = Array.from(f.message.matchAll(/`([^`]+)`/g), (m) => m[1]);
    const symbol = names[0] ? "⁦" + names[0] + "⁩" : "";
    const build = FA_DESCRIBERS[f.rule_id];
    if (!build) return f.message;
    return build(f, symbol);
  }
  function copy(title, text) {
    const b = btn(
      "action",
      async () => {
        try {
          await navigator.clipboard.writeText(text);
          b.textContent = t("Copied", "کپی شد");
          setTimeout(() => b.replaceChildren(icon("copy"), title), 1600);
        } catch {
          window.prompt(t("Copy this text", "این متن را کپی کنید"), text);
        }
      },
      icon("copy"),
      title,
    );
    return b;
  }
  function snippetNode(snip) {
    const wrap = box("codeSnippet");
    const head = box(
      "codeSnippetHead",
      code(snip.path + ":" + snip.start_line),
      el("span", "muted", language(snip.language || "text")),
    );
    const pre = el("pre", "", el("code"));
    const ol = el("ol", "codeLines");
    (snip.lines || []).forEach((line) => {
      const li = el("li", "", line);
      li.dir = "ltr";
      ol.append(li);
    });
    ol.start = Number(snip.start_line) || 1;
    pre.dir = "ltr";
    pre.append(ol);
    wrap.append(head, pre);
    if (snip.truncated)
      wrap.append(el("p", "muted codeTruncated", t("Excerpt is truncated for display.", "نمایش قطعهٔ کد کوتاه شده است.")));
    return wrap;
  }
  function detail(f) {
    const d = box(
      "detail",
      el("h3", "", t("Recommendation", "پیشنهاد اصلاح")),
      el("p", "", (fa && tips[f.rule_id]) || f.suggestion),
    );
    const snip = codeSnippets[f.id];
    if (snip) {
      d.append(el("h3", "", t("Relevant code", "قطعه کد مرتبط")), snippetNode(snip));
    }
    if (f.related_locations.length) {
      d.append(el("h3", "", t("Related locations", "محل‌های مرتبط")));
      for (const l of f.related_locations) d.append(box("", code(loc(l))));
    }
    const raw = el(
      "details",
      "",
      el("summary", "", t("Technical evidence", "شواهد فنی و پیام اصلی")),
    );
    const body = box(
      "raw",
      code(f.id),
      el("p", "", f.message),
      el("p", "", f.suggestion),
    );
    for (const e of f.evidence)
      body.append(
        box(
          "",
          el("b", "", e.kind + " · "),
          e.detail ?? e.value ?? e.text ?? JSON.stringify(e),
        ),
      );
    raw.append(body);
    d.append(
      raw,
      box(
        "actions",
        copy(t("Copy location", "کپی مسیر"), loc(f.location)),
        copy(t("Copy ID", "کپی شناسه"), f.id),
      ),
    );
    if (aiActive(f)) {
      d.append(
        box(
          "actions aiFindingActions",
          btn("action", () => openAiContext(f.id, "explain"), t("Explain with AI", "توضیح با AI")),
          btn("action", () => openAiContext(f.id, "fix"), t("Suggest a fix", "پیشنهاد اصلاح")),
          btn("action", () => openAiContext(f.id, "prompt"), t("Generate AI repair prompt", "ساخت پرامپت تعمیر با AI")),
        ),
      );
    }
    const td = el("td", "", d);
    td.colSpan = 6;
    return el("tr", "", td);
  }
  function select(id, title, values, selected, fn) {
    const n = identified(el("select"), id);
    n.setAttribute("aria-label", title);
    for (const [key, text] of values)
      n.add(new Option(text, key, false, selected === key));
    n.onchange = () => {
      page = 1;
      fn(n.value);
      $(id)?.focus({ preventScroll: true });
    };
    return n;
  }
  function search() {
    const input = identified(el("input"), "q");
    input.type = "search";
    input.dir = t("ltr", "rtl");
    input.placeholder = t(
      "Search findings or files…",
      "جست‌وجوی یافته یا فایل…",
    );
    input.value = q;
    input.setAttribute("aria-label", input.placeholder);
    input.oninput = () => {
      q = input.value;
      page = 1;
      table();
    };
    const row = box(
      "filters",
      el("label", "search", icon("search"), input, el("kbd", "", "/")),
    );
    if (projects.length > 1) {
      const projectValues = [
        ["", t("All projects", "همهٔ پروژه‌ها")],
        ...projects.map((p) => [projectOptionValue(p), projectLabel(projectOptionValue(p))]),
      ];
      row.append(
        select("project", t("All projects", "همهٔ پروژه‌ها"), projectValues, filters.project || "", (v) =>
          pick("project", v),
        ),
      );
    }
    for (const [key, title] of [
      ["severity", t("All severities", "همهٔ شدت‌ها")],
      ["rule_id", t("All rules", "همهٔ قوانین")],
      ["language", t("All languages", "همهٔ زبان‌ها")],
      ["status", t("All states", "همهٔ وضعیت‌ها")],
    ]) {
      if (!diff && key === "status") continue;
      const values = count((f) => f[key]).map(([k]) => [
        k,
        key === "language" ? language(k) : key === "rule_id" ? k : label(k),
      ]);
      row.append(
        select(key, title, [["", title], ...values], filters[key] || "", (v) =>
          pick(key, v),
        ),
      );
    }
    row.append(
      select(
        "confidence",
        t("All confidence levels", "همهٔ سطوح اطمینان"),
        [
          ["", t("All confidence levels", "همهٔ سطوح اطمینان")],
          ["high", label("high")],
          ["medium", label("medium")],
          ["low", label("low")],
        ],
        filters.confidence || "",
        (v) => pick("confidence", v),
      ),
      select(
        "kind",
        t("All finding types", "همهٔ انواع یافته"),
        [
          ["", t("All finding types", "همهٔ انواع یافته")],
          ["issue", t("Potential issues", "مشکلات احتمالی")],
          ["suggestion", t("Quality suggestions", "پیشنهادهای کیفیت")],
        ],
        filters.kind || "",
        (v) => pick("kind", v),
      ),
    );
    row.append(
      identified(
        btn(
          "reset",
          () => {
            filters = {};
            q = "";
            sort = "default";
            page = 1;
            render();
          },
          icon("refresh"),
          t("Reset", "پاک‌کردن"),
        ),
        "reset",
      ),
    );
    return row;
  }
  function findingMatches(f, query) {
    const passFilters = Object.entries(filters).every(([key, v]) => {
      if (!v) return true;
      if (key === "file") return path(f) === v;
      if (key === "project") return (projectRootFor(path(f)) || ".") === v;
      if (key === "kind") return findingClass(f) === v;
      if (key === "pathPrefix") return path(f).startsWith(v);
      return f[key] === v;
    });
    if (!passFilters) return false;
    if (!query) return true;
    return [f.message, describe(f), f.rule_id, label(f.rule_id), loc(f.location), f.language, f.id]
      .join(" ")
      .toLowerCase()
      .includes(query);
  }
  function sortFindings(list) {
    const rank = (f) => {
      const idx = sev.indexOf(f.severity);
      return idx < 0 ? sev.length : idx;
    };
    const confRank = (f) => {
      const order = ["high", "medium", "low"];
      const idx = order.indexOf(f.confidence);
      return idx < 0 ? order.length : idx;
    };
    if (sort === "file") {
      list.sort((a, b) => path(a).localeCompare(path(b)) || a.location.line - b.location.line);
    } else if (sort === "severity") {
      list.sort((a, b) => rank(a) - rank(b) || confRank(a) - confRank(b) || path(a).localeCompare(path(b)) || a.location.line - b.location.line);
    } else if (sort === "rule") {
      list.sort((a, b) => a.rule_id.localeCompare(b.rule_id) || rank(a) - rank(b));
    } else {
      list.sort((a, b) => {
        const severity = rank(a) - rank(b);
        if (severity) return severity;
        if (diff) {
          const intro = Number(b.status === "introduced") - Number(a.status === "introduced");
          if (intro) return intro;
        }
        return confRank(a) - confRank(b) || a.rule_id.localeCompare(b.rule_id) || path(a).localeCompare(path(b)) || a.location.line - b.location.line;
      });
    }
    return list;
  }
  function toggleFinding(id, opened) {
    if (opened) expanded.delete(id);
    else expanded.add(id);
    table();
    $("detail-" + id)?.focus({ preventScroll: true });
  }
  function findingRow(f) {
    const opened = expanded.has(f.id);
    const b = btn("open", () => toggleFinding(f.id, opened), icon("arrow"));
    b.id = "detail-" + f.id;
    b.setAttribute("aria-expanded", String(opened));
    b.setAttribute("aria-label", t("Details for ", "جزئیات ") + loc(f.location));
    const message = el("td", "message", el("b", "", label(f.rule_id)), box("muted", describe(f)));
    const kindBadge = el("span", "status kind " + findingClass(f), findingClass(f) === "issue" ? t("Potential issue", "مشکل احتمالی") : t("Quality suggestion", "پیشنهاد کیفیت"));
    message.append(el("span", "status confidence " + f.confidence, t("confidence: ", "اطمینان: ") + label(f.confidence)), kindBadge);
    if (diff) message.prepend(el("span", "status " + f.status, label(f.status)));
    const sourceClass = (f.evidence || []).find((e) => e.kind === "source-class");
    if (sourceClass) {
      const badge = el(
        "span",
        "status source-class",
        t("generated", "تولیدشده"),
      );
      badge.title = sourceClass.detail || "";
      message.append(badge);
    }
    const selectBox = el("input", "findingSelect");
    selectBox.type = "checkbox";
    selectBox.dataset.findingSelect = f.id;
    selectBox.checked = selectedFindings.has(f.id);
    selectBox.setAttribute("aria-label", t("Select finding for AI chat: ", "انتخاب یافته برای چت AI: ") + loc(f.location));
    selectBox.onclick = (e) => e.stopPropagation();
    selectBox.onchange = () => {
      if (selectBox.checked) selectedFindings.add(f.id);
      else selectedFindings.delete(f.id);
      document.dispatchEvent(new CustomEvent("vibelint:selection", { detail: Array.from(selectedFindings) }));
    };
    const row = el(
      "tr",
      "finding",
      el("td", "selectCell", selectBox),
      el("td", "", el("span", "pill " + f.severity, label(f.severity))),
      el("td", "", code(f.rule_id)),
      message,
      el(
        "td",
        "where",
        code(loc(f.location)),
        box("muted filelanguage", el("i", "dot " + f.language), language(f.language)),
      ),
      el("td", "", b),
    );
    row.onclick = (e) => {
      if (e.target.closest("button")) return;
      if (window.getSelection().toString()) return;
      b.click();
    };
    return { row, opened };
  }
  function tableHead() {
    const header = el("tr");
    const titles = [
      t("Select", "انتخاب"),
      t("Severity", "شدت"),
      t("Rule", "قانون"),
      t("Finding", "شرح یافته"),
      t("Location", "محل"),
      t("Details", "جزئیات"),
    ];
    for (const title of titles) header.append(el("th", "", title));
    return el("thead", "", header);
  }
  function emptyResults(query) {
    if (query || all.length) return t("No matching findings", "یافته‌ای با این فیلترها وجود ندارد");
    return t("No findings to display", "یافته‌ای برای نمایش وجود ندارد");
  }
  function renderPager(out, total) {
    if (total <= limit || printing) return;
    const pages = Math.ceil(total / limit);
    const move = (step) => {
      page += step;
      table();
      $("findings").scrollIntoView();
    };
    const prev = btn("action", () => move(-1), t("Previous", "قبلی"));
    const next = btn("action", () => move(1), t("Next", "بعدی"));
    prev.disabled = page === 1;
    next.disabled = page === pages;
    out.append(box("pages", prev, num(page) + " / " + num(pages), next));
  }
  function table() {
    const query = q.trim().toLowerCase();
    const list = sortFindings(all.filter((f) => findingMatches(f, query)));
    $("counts").textContent = num(list.length) + " / " + num(all.length);
    const out = $("results");
    out.replaceChildren();
    if (!list.length) {
      out.append(box("empty", emptyResults(query)));
      return;
    }
    const body = el("tbody");
    const tab = el("table", "", tableHead(), body);
    const shown = printing ? list : list.slice((page - 1) * limit, page * limit);
    for (const f of shown) {
      const { row, opened } = findingRow(f);
      body.append(row);
      if (opened) body.append(detail(f));
    }
    out.append(tab);
    renderPager(out, list.length);
  }
  let printing = false;
  window.onbeforeprint = () => {
    printing = true;
    table();
  };
  window.onafterprint = () => {
    printing = false;
    table();
  };
  function download() {
    const a = el("a");
    const url = URL.createObjectURL(
      new Blob([JSON.stringify(data, null, 2)], { type: "application/json" }),
    );
    a.href = url;
    a.download = "vibelint-" + data.mode + ".json";
    a.click();
    setTimeout(() => URL.revokeObjectURL(url), 1500);
  }
  document.addEventListener("keydown", (e) => {
    if (
      e.key === "/" &&
      !e.ctrlKey &&
      !e.altKey &&
      !e.metaKey &&
      !e.target.matches("input,select,textarea")
    ) {
      e.preventDefault();
      $("q").focus();
    }
  });
  function pageTitle() {
    if (diff) return t("Change review", "گزارش تغییرات");
    return t("Code overview", "گزارش تحلیل کد");
  }
  function buildSwitcher() {
    const switcher = box("switch");
    for (const [value, name] of [
      [false, "English"],
      [true, "فارسی"],
    ]) {
      const button = btn(
        "",
        () => {
          fa = value;
          try {
            localStorage.setItem("vibelint.locale", t("en", "fa"));
          } catch {}
          render();
        },
        name,
      );
      switcher.append(toggle(button, fa === value));
    }
    return switcher;
  }
  function buildTopbar(switcher) {
    const wordmark = el("bdi", "brandWord", el("span", "brandVibe", "Vibe"), el("span", "brandLint", "Lint"));
    wordmark.dir = "ltr";
    const brand = box("brand", box("mark mark3d", vlBrandLogo3d(50)), wordmark, code("v" + data.tool_version));
    const printBtn = btn(
      "action print",
      () => window.print(),
      vlIcon3d("print", 20),
      el("span", "", t("Print / PDF", "چاپ / PDF")),
    );
    printBtn.setAttribute("aria-label", t("Print / PDF", "چاپ / PDF"));
    const top = el("header", "", box("wrap toolbar", brand, box("actions", switcher, printBtn)));
    return { top, brand };
  }
  function buildMeta() {
    const names = Object.keys(c.languages).sort().map(language);
    const meta = box("meta");
    for (const name of names) {
      meta.append(el("span", "langTag", el("i", "dot " + name.toLowerCase()), name));
    }
    if (diff) meta.append(code(data.base_revision));
    return meta;
  }
  // ---------- Optional online AI review ----------
  const AI_RULES = ["DEAD001", "DEAD002", "DUP001", "CPLX001", "DEP001", "DEP002"];
  const AI_SAFE_EVIDENCE = new Set([
    "complexity",
    "counting",
    "language",
    "language-family",
    "visibility",
    "references",
    "reachable-path",
    "structural match",
    "tokens",
    "excluded-evidence",
    "coverage",
    "imports",
    "excluded",
    "self-reference",
    "uncertain",
    "caveat",
  ]);
  const AI_MAX_FINDINGS = 15;
  const AI_MAX_SNIPPET_CHARS = 4000;
  const AI_MAX_SNIPPET_LINES = 60;
  const AI_URL = "https://vibelint.zyrondev.ir/v1/review";
  const AI_PATH_EXTS = [".rs", ".ts", ".tsx", ".js", ".jsx", ".mjs", ".cjs", ".py", ".go", ".java", ".toml", ".json"];
  const AI_REASONING_TAGS = ["think", "thinking", "thought", "reasoning", "analysis"];
  const AI_SENSITIVE_WORDS = [
    "password",
    "passwd",
    "pwd",
    "secret",
    "secrets",
    "token",
    "apikey",
    "api_key",
    "access_key",
    "private_key",
    "client_secret",
    "authorization",
    "bearer",
    "credential",
    "credentials",
    "cookie",
  ];
  const AI_SENSITIVE_SUFFIXES = [
    "token",
    "secret",
    "password",
    "passwd",
    "credential",
    "credentials",
    "apikey",
    "accesskey",
    "privatekey",
    "cookie",
  ];
  const AI_SENSITIVE_CONTAINS = [
    "apikey",
    "accesskey",
    "privatekey",
    "clientsecret",
    "secretkey",
    "signingkey",
    "encryptionkey",
    "masterkey",
    "authorization",
  ];
  const AI_SEV_RANK = { high: 3, medium: 2, low: 1 };
  function aiActive(f) {
    return AI_RULES.includes(f.rule_id) && isActiveFinding(f);
  }
  function aiRuleRank(rule) {
    const index = AI_RULES.indexOf(rule);
    return index < 0 ? 6 : index;
  }
  function aiTruncate(s, max) {
    s = String(s);
    if (s.length <= max) return s;
    const budget = Math.max(0, max - 1);
    let out = "";
    for (const ch of s) {
      if (out.length + ch.length > budget) break;
      out += ch;
    }
    return out + "…";
  }
  function aiCounts(findings) {
    return AI_RULES.map((rule) => {
      let active = 0;
      let introduced = 0;
      for (const f of findings) {
        if (f.rule_id !== rule || !isActiveFinding(f)) continue;
        active += 1;
        if (f.status === "introduced") introduced += 1;
      }
      return [active, introduced];
    });
  }
  function aiInScope(f) {
    const p = path(f);
    if (ui.aiProject) {
      const target = projects.find(
        (x) => (x.root || ".") === ui.aiProject || x.id === ui.aiProject || x.name === ui.aiProject,
      );
      if (!target) return false;
      if ((projectRootFor(p) || ".") !== (target.root || ".")) return false;
    }
    if (ui.aiLanguage && aiLanguageFor(p) !== ui.aiLanguage) return false;
    const mod = String(ui.aiModule || "").trim().replace(/\\/g, "/").replace(/^\.\//, "").replace(/\/+$/, "");
    if (mod && mod !== "." && !(p === mod || p.startsWith(mod + "/"))) return false;
    return true;
  }
  function aiScopedFindings(list) {
    return list.filter(aiInScope);
  }
  function aiSortedActive() {
    return aiScopedFindings(all.filter(aiActive))
      .slice()
      .sort((a, b) => {
        const intro = Number(b.status === "introduced") - Number(a.status === "introduced");
        if (intro) return intro;
        const sev = (AI_SEV_RANK[b.severity] || 0) - (AI_SEV_RANK[a.severity] || 0);
        if (sev) return sev;
        const conf = (AI_SEV_RANK[b.confidence] || 0) - (AI_SEV_RANK[a.confidence] || 0);
        if (conf) return conf;
        const rr = aiRuleRank(a.rule_id) - aiRuleRank(b.rule_id);
        if (rr) return rr;
        return String(a.id).localeCompare(String(b.id));
      });
  }
  function aiSensitiveToken(token) {
    const lower = token.toLowerCase();
    if (AI_SENSITIVE_WORDS.includes(lower)) return true;
    if (["_key", "-key", "_token", "-token", "_secret", "-secret", "_password", "-password"].some((s) => lower.endsWith(s))) {
      return true;
    }
    const normalized = lower.replace(/[_-]/g, "");
    if (AI_SENSITIVE_SUFFIXES.some((s) => normalized.endsWith(s))) return true;
    return AI_SENSITIVE_CONTAINS.some((s) => normalized.includes(s));
  }
  function aiRedactTokens(line) {
    return line
      .replace(/\bBearer\s+[A-Za-z0-9._~+/=-]{8,}/gi, "Bearer [REDACTED]")
      .replace(/\b(?:cfut_[A-Za-z0-9_-]{6,}|sk[-_][A-Za-z0-9_-]{6,}|gh[pousr]_[A-Za-z0-9_]{6,}|github_pat_[A-Za-z0-9_]{6,}|xox[baprs]-[A-Za-z0-9-]{6,})(?![A-Za-z0-9_-])/gi, "[REDACTED]")
      .replace(/\bAKIA[0-9A-Z]{16,}(?![0-9A-Z])/g, "[REDACTED]")
      .replace(/\beyJ[A-Za-z0-9._-]{17,}(?![A-Za-z0-9._-])/gi, "[REDACTED]");
  }
  function aiRedactUrls(line) {
    return line.replace(/([A-Za-z][A-Za-z0-9+.-]*:\/\/)([^/\s?#]+)@/g, "$1[REDACTED]@");
  }
  function aiRedactAssignments(line) {
    const re = /[A-Za-z_][A-Za-z0-9_-]*/g;
    let match;
    while ((match = re.exec(line))) {
      if (!aiSensitiveToken(match[0])) continue;
      const after = match.index + match[0].length;
      const tail = line.slice(after, after + 8);
      const sep = tail.search(/[=:]/);
      if (sep >= 0) return line.slice(0, after + sep + 1) + " [REDACTED]";
    }
    return line;
  }
  function aiRedactLine(line) {
    return aiRedactAssignments(aiRedactUrls(aiRedactTokens(line)));
  }
  function aiRedact(text) {
    const lines = String(text).split("\n");
    let inPem = false;
    return lines
      .map((raw) => {
        const line = raw.endsWith("\r") ? raw.slice(0, -1) : raw;
        if (inPem) {
          if (line.includes("-----END")) inPem = false;
          return "[REDACTED PRIVATE KEY]";
        }
        const begin = line.indexOf("-----BEGIN");
        if (begin >= 0 && line.slice(begin).includes("PRIVATE KEY")) {
          if (!line.slice(begin).includes("-----END")) inPem = true;
          return "[REDACTED PRIVATE KEY]";
        }
        return aiRedactLine(line);
      })
      .join("\n");
  }
  function aiLooksLikePath(core) {
    if (core.includes("/") || core.includes("\\")) return true;
    const lower = core.toLowerCase().replace(/(?::\d+){1,2}$/, "");
    return AI_PATH_EXTS.some((ext) => lower.endsWith(ext));
  }
  function aiStripPaths(text) {
    return String(text)
      .split(/\s+/)
      .filter(Boolean)
      .map((token) => {
        const core = token.replace(/^[`"'(),;:\[\]{}]+|[`"'(),;:\[\]{}]+$/g, "");
        return aiLooksLikePath(core) ? "[path]" : token;
      })
      .join(" ");
  }
  function aiNumberAfter(text, marker) {
    const index = text.indexOf(marker);
    if (index < 0) return null;
    const match = text.slice(index + marker.length).trimStart().match(/^(\d+)/);
    if (!match) return null;
    const value = Number(match[1]);
    return Number.isSafeInteger(value) && value >= 1 && value <= 1000000 ? value : null;
  }
  function aiComplexityMeasurements(f) {
    const out = {};
    for (const item of f.evidence || []) {
      if (item.kind !== "complexity") continue;
      const detail = String(item.detail || "");
      const cyclomatic = aiNumberAfter(detail, "cyclomatic score ");
      if (cyclomatic != null) out.cyclomatic = cyclomatic;
      const threshold = aiNumberAfter(detail, "strictly above ");
      if (threshold != null) out.threshold = threshold;
    }
    return out;
  }
  function aiMeasurements(f) {
    const out = aiComplexityMeasurements(f);
    if (f.rule_id === "DUP001" && (f.related_locations || []).length) {
      out.copies = Math.min(1000000, f.related_locations.length + 1);
    }
    return Object.keys(out).length ? out : null;
  }
  function aiFindingPayload(f) {
    const evidence = [];
    for (const item of f.evidence || []) {
      if (!AI_SAFE_EVIDENCE.has(item.kind)) continue;
      const line = `${item.kind}: ${item.detail ?? ""}`;
      const clean = aiTruncate(aiStripPaths(aiRedact(line)).replace(/[\u0000-\u001f\u007f-\u009f\u061c\u200e\u200f\u202a-\u202e\u2066-\u2069]/g, ""), 200);
      if (clean.trim()) evidence.push(clean);
      if (evidence.length === 3) break;
    }
    const out = {
      rule: f.rule_id,
      severity: f.severity,
      confidence: f.confidence,
      category: f.category || categoryFor(f.rule_id),
      status: f.status,
      evidence,
    };
    const measurements = aiMeasurements(f);
    if (measurements) out.measurements = measurements;
    return out;
  }

  const AI_LANGUAGE_SUFFIXES = [
    [".rs", "rust"],
    [".tsx", "tsx"],
    [".jsx", "jsx"],
    [".ts", "typescript"],
    [".mts", "typescript"],
    [".cts", "typescript"],
    [".js", "javascript"],
    [".mjs", "javascript"],
    [".cjs", "javascript"],
    [".py", "python"],
    [".pyi", "python"],
    [".go", "go"],
    [".java", "java"],
    [".vue", "vue"],
    [".svelte", "svelte"],
    [".html", "html"],
    [".htm", "html"],
    [".css", "css"],
    [".scss", "css"],
    [".sass", "css"],
    [".less", "css"],
    [".sql", "sql"],
    [".json", "json"],
    [".jsonc", "json"],
    [".yaml", "yaml"],
    [".yml", "yaml"],
    [".toml", "toml"],
    [".xml", "xml"],
    [".xsd", "xml"],
    [".md", "markdown"],
    [".markdown", "markdown"],
    [".c", "c"],
    [".h", "c"],
    [".cpp", "cpp"],
    [".cxx", "cpp"],
    [".hh", "cpp"],
    [".hxx", "cpp"],
    [".phtml", "php"],
    [".gemspec", "ruby"],
    [".cc", "cpp"],
    [".hpp", "cpp"],
    [".cs", "csharp"],
    [".php", "php"],
    [".kt", "kotlin"],
    [".kts", "kotlin"],
    [".swift", "swift"],
    [".rb", "ruby"],
    [".dart", "dart"],
    [".lua", "lua"],
    [".scala", "scala"],
    [".sh", "shell"],
    [".bash", "shell"],
    [".ps1", "powershell"],
  ];
  function aiLanguageFor(filePath) {
    const lower = String(filePath || "").toLowerCase();
    const name = lower.split("/").pop() || "";
    if (name === "dockerfile" || name.startsWith("dockerfile.")) return "dockerfile";
    if (["makefile", "gnumakefile", "cmakelists.txt"].includes(name)) return "build";
    const found = AI_LANGUAGE_SUFFIXES.find(([suffix]) => lower.endsWith(suffix));
    return found ? found[1] : "text";
  }
  function aiErrorMessage(code) {
    const messages = {
      "no-active": t("No active findings to review.", "یافتهٔ فعالی برای بررسی وجود ندارد."),
      "pick-finding": t("Select an active finding for context review.", "برای بررسی زمینه، یک یافتهٔ فعال انتخاب کنید."),
      "snippet-required": t(
        "Paste a minimal source snippet for the selected finding.",
        "قطعهٔ کد کوتاهی از یافتهٔ انتخاب‌شده را وارد کنید.",
      ),
      "snippet-lines": t(
        `Snippet is longer than ${AI_MAX_SNIPPET_LINES} lines. Paste a smaller excerpt.`,
        `قطعهٔ کد بیش از ${num(AI_MAX_SNIPPET_LINES)} خط است. بخش کوتاه‌تری وارد کنید.`,
      ),
      "snippet-size": t(
        `Snippet is longer than ${AI_MAX_SNIPPET_CHARS} characters after redaction. Paste a smaller excerpt.`,
        `قطعهٔ کد پس از پاک‌سازی بیش از ${num(AI_MAX_SNIPPET_CHARS)} نویسه است. بخش کوتاه‌تری وارد کنید.`,
      ),
      "too-large": t("Prepared request exceeds the size limit.", "حجم درخواست آماده‌شده از حد مجاز بیشتر است."),
    };
    return messages[code] || "";
  }
  function aiWrapPayload(obj, hint) {
    const json = JSON.stringify(obj);
    const bytes = new TextEncoder().encode(json).length;
    if (bytes > 30000) return { object: obj, json, error: "too-large", hint };
    return { object: obj, json, error: "", hint };
  }
  function aiDefaultStartLine(finding) {
    const line = Number(finding?.location?.line || 1);
    const safe = Number.isSafeInteger(line) ? line : 1;
    return Math.min(10000000, Math.max(1, safe - 12));
  }
  function aiError(code) {
    return { object: null, json: "", error: code, hint: "" };
  }
  function aiSummaryPayload(lang, mode) {
    const obj = { mode, lang, counts: aiCounts(aiScopedFindings(all)) };
    return {
      object: obj,
      json: JSON.stringify(obj),
      error: "",
      hint: t(
        "Level 1 sends only aggregate rule counts. No code, paths, file names or project names are included.",
        "سطح ۱ فقط شمارش کلی قوانین را می‌فرستد. هیچ کد، مسیر، نام فایل یا نام پروژه‌ای ارسال نمی‌شود.",
      ),
    };
  }
  function aiFindingsHint(activeCount) {
    if (activeCount > AI_MAX_FINDINGS) {
      return t(
        `Only the first ${AI_MAX_FINDINGS} of ${activeCount} active findings are included. Evidence is redacted and truncated; no paths or source code are sent.`,
        `فقط ${num(AI_MAX_FINDINGS)} یافتهٔ فعال از ${num(activeCount)} یافته در payload قرار گرفته است. شواهد پاک‌سازی و کوتاه شده‌اند؛ مسیر و کد سورس ارسال نمی‌شود.`,
      );
    }
    return t(
      "Sensitive-looking values are redacted and evidence is truncated. No file paths or source code are sent.",
      "مقادیر حساس پاک‌سازی و شواهد کوتاه می‌شوند. مسیر فایل و کد سورس ارسال نمی‌شود.",
    );
  }
  function aiFindingsPayload(active, lang, mode) {
    const scoped = aiScopedFindings(all);
    const aggregated = [];
    const seenDup = new Map();
    for (const f of active) {
      const payload = aiFindingPayload(f);
      if (f.rule_id === "DUP001") {
        const key = JSON.stringify(payload);
        if (seenDup.has(key)) {
          seenDup.get(key).count += 1;
          continue;
        }
        const entry = { payload, count: 1 };
        seenDup.set(key, entry);
        aggregated.push(entry);
      } else {
        aggregated.push({ payload, count: 1 });
      }
      if (aggregated.length >= AI_MAX_FINDINGS) break;
    }
    for (const entry of aggregated) {
      if (entry.count > 1 && entry.payload.evidence.length) {
        const suffix = ` [aggregated: ${entry.count} identical duplicate findings]`;
        entry.payload.evidence[0] = aiTruncate(entry.payload.evidence[0], 200 - suffix.length) + suffix;
      }
    }
    const obj = {
      level: "findings",
      lang,
      mode,
      counts: aiCounts(scoped),
      findings: aggregated.map((x) => x.payload),
    };
    const hint =
      aggregated.length < active.length
        ? t(
            `Only ${num(aggregated.length)} grouped summaries of ${num(active.length)} active scoped findings are included. Evidence is redacted and truncated; no paths or source code are sent.`,
            `فقط ${num(aggregated.length)} خلاصه از ${num(active.length)} یافتهٔ فعال در محدودهٔ انتخابی ارسال می‌شود. شواهد پاک‌سازی و کوتاه شده‌اند؛ مسیر و کد سورس ارسال نمی‌شود.`,
          )
        : aiFindingsHint(active.length);
    return aiWrapPayload(obj, hint);
  }
  function aiNormalizeSnippet(raw) {
    const text = String(raw || "");
    if (text.length > 20000) return { error: "snippet-size" };
    const normalized = text.replace(/\r\n?/g, "\n").replace(/\n+$/, "");
    const lines = normalized.split("\n");
    if (lines.length > AI_MAX_SNIPPET_LINES) return { error: "snippet-lines" };
    const code = aiRedact(normalized).replace(/[\u0000-\u0008\u000b-\u001f\u007f-\u009f\u061c\u200e\u200f\u202a-\u202e\u2066-\u2069]/g, "");
    if (code.length > AI_MAX_SNIPPET_CHARS) return { error: "snippet-size" };
    return { code };
  }
  function aiStartLine(startText, finding) {
    const parsed = Number(String(startText || "").trim());
    return Number.isInteger(parsed) && parsed >= 1 && parsed <= 10000000 ? parsed : aiDefaultStartLine(finding);
  }
  function aiContextPayload(active, lang, mode, findingId, goal, snippetText, startText) {
    const finding = active.find((f) => f.id === findingId);
    if (!finding) return aiError("pick-finding");
    const raw = String(snippetText || "");
    if (!raw.trim()) return aiError("snippet-required");
    const normalized = aiNormalizeSnippet(raw);
    if (normalized.error) return aiError(normalized.error);
    const obj = {
      level: "context",
      lang,
      mode,
      goal: goal || "explain",
      finding: aiFindingPayload(finding),
      snippet: {
        language: aiLanguageFor(finding.location?.path || ""),
        start_line: aiStartLine(startText, finding),
        code: normalized.code,
      },
    };
    return aiWrapPayload(
      obj,
      t(
        "Common secret shapes and sensitive assignments are redacted below. Review the exact payload; the snippet leaves your machine only after you confirm.",
        "الگوهای رایج اطلاعات حساس و انتساب‌های حساس در پایین پاک‌سازی شده‌اند. بدنهٔ دقیق را بررسی کنید؛ قطعهٔ کد فقط پس از تأیید شما از دستگاه خارج می‌شود.",
      ),
    );
  }
  function aiBuildPayload(findingId, goal, snippetText, startText) {
    const active = aiSortedActive();
    if (!active.length) return aiError("no-active");
    const lang = fa ? "fa" : "en";
    const mode = diff ? "diff" : "scan";
    if (ui.aiMode === "summary") return aiSummaryPayload(lang, mode);
    if (ui.aiMode === "findings") return aiFindingsPayload(active, lang, mode);
    return aiContextPayload(active, lang, mode, findingId, goal, snippetText, startText);
  }
  function aiReasoningTagAt(source, start) {
    const match = /^(\/?)([A-Za-z]+)(?=$|[^A-Za-z0-9_])/.exec(source.slice(start + 1, start + 12));
    if (!match || !AI_REASONING_TAGS.includes(match[2].toLowerCase())) return null;
    const afterName = start + 1 + match[0].length;
    const gt = source.indexOf(">", afterName);
    if (gt < 0) return null;
    return {
      closing: match[1] === "/",
      selfClosing: source.slice(afterName, gt).trimEnd().endsWith("/"),
      end: gt + 1,
    };
  }
  function aiStripReasoning(text) {
    const source = String(text);
    const lastGt = source.lastIndexOf(">");
    let out = "";
    let depth = 0;
    let last = 0;
    let index = source.indexOf("<");
    while (index >= 0 && index < lastGt) {
      const tag = aiReasoningTagAt(source, index);
      if (tag) {
        if (depth === 0) out += source.slice(last, index);
        if (tag.closing) depth = Math.max(0, depth - 1);
        else if (!tag.selfClosing) depth += 1;
        last = tag.end;
        index = source.indexOf("<", tag.end);
      } else {
        index = source.indexOf("<", index + 1);
      }
    }
    if (depth === 0) out += source.slice(last);
    return out;
  }
  function aiCleanText(text) {
    return aiStripReasoning(text)
      .replace(/[\u0000-\u0009\u000b-\u001f\u007f-\u009f\u061c\u200e\u200f\u202a-\u202e\u2066-\u2069]/g, "")
      .trim();
  }
  function aiCopyButton(label, getText) {
    const button = btn(
      "action aiCopy",
      async () => {
        try {
          await navigator.clipboard.writeText(getText());
          button.textContent = t("Copied", "کپی شد");
          setTimeout(() => button.replaceChildren(icon("copy"), label), 1600);
        } catch {
          window.prompt(t("Copy this text", "این متن را کپی کنید"), getText());
        }
      },
      icon("copy"),
      label,
    );
    return button;
  }
  function aiAnswerBody(text) {
    const body = box("aiAnswerBody");
    body.dir = "auto";
    for (const raw of String(text).split(/\r?\n/)) {
      const line = raw.trimEnd();
      if (!line.trim()) continue;
      const match = line.match(/^\s*(?:priority\s*#?(\d+)\s*[:.)-]?|(\d{1,2})[.)]|[-*•])\s+(.*)$/i);
      if (match) {
        const label = match[1] || match[2];
        const content = match[3] || line.trim();
        const row = box("aiPoint");
        if (label) {
          row.append(el("span", "aiPriority", "P" + label));
        } else {
          row.append(el("span", "aiBullet", "•"));
        }
        row.append(el("span", "aiPointText", content));
        body.append(row);
      } else {
        body.append(el("p", "", line));
      }
    }
    if (!body.childNodes.length) body.append(el("p", "", text));
    return body;
  }
  function openAiContext(id, goal) {
    document.dispatchEvent(new CustomEvent("vibelint:open-ai", { detail: { id, goal } }));
  }
  function aiSection() {
    let active = aiSortedActive();
    const anyActive = all.some(aiActive);
    const wrap = identified(el("details", "aiPanel"), "ai-panel");
    wrap.append(el("summary", "", "✦  " + t("VibeLint AI · Optional online review", "وایب‌لینت AI · بررسی آنلاین اختیاری")));
    if (!anyActive) {
      wrap.append(el("p", "", t("No active findings to review.", "یافتهٔ فعالی برای بررسی وجود ندارد.")));
      aiControls = null;
      return wrap;
    }
    if (!ui.aiFinding || !active.some((f) => f.id === ui.aiFinding)) ui.aiFinding = active[0]?.id || "";
    const intro = el(
      "p",
      "",
      t(
        "Offline analysis is always the default. Choose a review level, inspect the exact payload below, and confirm before anything leaves this device. The gateway forwards only that payload to an external AI provider and may use a backup provider. Never paste secrets; common secret shapes are redacted, but you are responsible for what you send.",
        "تحلیل آفلاین همیشه پیش‌فرض است. سطح بررسی را انتخاب کنید، بدنهٔ دقیق زیر را ببینید و پیش از خروج هر داده از این دستگاه تأیید کنید. دروازه فقط همین داده را به سرویس هوش مصنوعی خارجی و در صورت نیاز سرویس پشتیبان می‌فرستد. هرگز اطلاعات حساس وارد نکنید؛ الگوهای رایج پاک‌سازی می‌شوند اما مسئولیت دادهٔ ارسالی با شماست.",
      ),
    );
    const controls = box("aiControls");
    const fields = box("aiFields");
    const modeSel = identified(el("select"), "ai-mode");
    modeSel.setAttribute("aria-label", t("AI review level", "سطح بررسی هوش مصنوعی"));
    for (const [value, label] of [
      ["summary", t("Summary · counts only", "خلاصه · فقط شمارش")],
      ["findings", t("Findings · sanitized summaries", "یافته‌ها · خلاصه‌های پاک‌سازی‌شده")],
      ["context", t("Context · one finding + snippet", "زمینه · یک یافته + قطعهٔ کد")],
    ]) {
      modeSel.add(new Option(label, value, false, ui.aiMode === value));
    }
    const findingSel = identified(el("select"), "ai-finding");
    findingSel.setAttribute("aria-label", t("Finding for context review", "یافته برای بررسی زمینه"));
    for (const f of active) {
      const label = `${f.rule_id} · ${loc(f.location)} · ${aiTruncate(describe(f), 70)}`;
      findingSel.add(new Option(label, f.id, false, ui.aiFinding === f.id));
    }
    findingSel.value = ui.aiFinding;
    const goalSel = identified(el("select"), "ai-goal");
    goalSel.setAttribute("aria-label", t("Context review goal", "هدف بررسی زمینه"));
    for (const [value, label] of [
      ["explain", t("Explain the finding", "توضیح یافته")],
      ["fix", t("Suggest a fix", "پیشنهاد اصلاح")],
      ["prompt", t("Generate a repair prompt", "ساخت پرامپت تعمیر")],
    ]) {
      goalSel.add(new Option(label, value, false, ui.aiGoal === value));
    }
    const startInput = identified(el("input"), "ai-start-line");
    startInput.type = "number";
    startInput.min = "1";
    startInput.max = "10000000";
    startInput.value = String(aiDefaultStartLine(active.find((f) => f.id === ui.aiFinding)));
    startInput.setAttribute("aria-label", t("Snippet start line", "شمارهٔ خط شروع قطعه"));
    const snippetInput = identified(el("textarea"), "ai-snippet");
    snippetInput.rows = 6;
    snippetInput.spellcheck = false;
    snippetInput.dir = "ltr";
    snippetInput.placeholder = t(
      "Paste only the few lines needed to understand this finding. Do not paste .env files or credentials.",
      "فقط چند خط لازم برای درک این یافته را وارد کنید. فایل‌های .env یا اعتبارنامه‌ها را وارد نکنید.",
    );
    snippetInput.setAttribute("aria-label", t("Source snippet for context review", "قطعهٔ کد برای بررسی زمینه"));
    const field = (label, control) => el("label", "aiField", el("span", "", label), control);
    const scopeFields = box("aiScopeFields");
    const scopeProjectSel = identified(el("select"), "ai-scope-project");
    scopeProjectSel.setAttribute("aria-label", t("AI project scope", "محدودهٔ پروژه برای AI"));
    scopeProjectSel.add(new Option(t("All projects", "همهٔ پروژه‌ها"), "", false, !ui.aiProject));
    for (const p of projects) {
      const value = projectOptionValue(p);
      scopeProjectSel.add(new Option(projectLabel(value), value, false, ui.aiProject === value));
    }
    const scopeLanguageSel = identified(el("select"), "ai-scope-language");
    scopeLanguageSel.setAttribute("aria-label", t("AI language scope", "محدودهٔ زبان برای AI"));
    scopeLanguageSel.add(new Option(t("All languages", "همهٔ زبان‌ها"), "", false, !ui.aiLanguage));
    const scopeLanguages = [...new Set(all.filter(aiActive).map((f) => aiLanguageFor(path(f))))].sort();
    for (const lang of scopeLanguages) {
      scopeLanguageSel.add(new Option(language(lang), lang, false, ui.aiLanguage === lang));
    }
    const scopeModuleInput = identified(el("input"), "ai-scope-module");
    scopeModuleInput.type = "text";
    scopeModuleInput.dir = "ltr";
    scopeModuleInput.placeholder = t("Module prefix, e.g. src/feature", "پیشوند ماژول، مثلاً src/feature");
    scopeModuleInput.value = ui.aiModule;
    scopeModuleInput.setAttribute("aria-label", t("AI module path prefix", "پیشوند مسیر ماژول برای AI"));
    scopeFields.append(
      field(t("Project scope", "محدودهٔ پروژه"), scopeProjectSel),
      field(t("Language scope", "محدودهٔ زبان"), scopeLanguageSel),
      field(t("Module prefix", "پیشوند ماژول"), scopeModuleInput),
    );
    const contextFields = identified(box("aiContextFields"), "ai-context-fields");
    contextFields.append(
      field(t("Finding", "یافته"), findingSel),
      field(t("Goal", "هدف"), goalSel),
      field(t("Start line", "خط شروع"), startInput),
      field(t("Minimal source snippet", "قطعهٔ کد کوتاه"), snippetInput),
      el(
        "p",
        "aiLimitNote",
        t(
          `Limits: ${AI_MAX_SNIPPET_LINES} lines and ${AI_MAX_SNIPPET_CHARS} characters after redaction.`,
          `محدودیت: ${num(AI_MAX_SNIPPET_LINES)} خط و ${num(AI_MAX_SNIPPET_CHARS)} نویسه پس از پاک‌سازی.`,
        ),
      ),
    );
    fields.append(scopeFields, field(t("Review level", "سطح بررسی"), modeSel), contextFields);
    const preview = identified(el("pre"), "ai-preview");
    preview.dir = "ltr";
    const hint = identified(box("aiHint"), "ai-hint");
    const previewWrap = box(
      "aiPreviewWrap",
      el("h3", "", t("Exact data to send", "دادهٔ دقیق برای ارسال")),
      preview,
      hint,
    );
    const consent = identified(el("input"), "ai-consent");
    consent.type = "checkbox";
    const consentLabel = identified(el("span"), "ai-consent-label");
    const consentWrap = el("label", "aiConsent", consent, consentLabel);
    const send = identified(
      btn("action primary", () => submit(), t("Send for AI review", "ارسال برای بررسی AI")),
      "ai-submit",
    );
    const result = identified(box("aiResult"), "ai-result");
    result.setAttribute("role", "status");
    result.setAttribute("aria-live", "polite");
    const lockable = [scopeProjectSel, scopeLanguageSel, scopeModuleInput, modeSel, findingSel, goalSel, startInput, snippetInput];
    let built = { object: null, json: "", error: "", hint: "" };

    function refreshScopedFindings() {
      active = aiSortedActive();
      if (!ui.aiFinding || !active.some((f) => f.id === ui.aiFinding)) ui.aiFinding = active[0]?.id || "";
      findingSel.replaceChildren();
      for (const f of active) {
        const label = `${f.rule_id} · ${loc(f.location)} · ${aiTruncate(describe(f), 70)}`;
        findingSel.add(new Option(label, f.id, false, ui.aiFinding === f.id));
      }
      findingSel.value = ui.aiFinding;
    }
    function applyScope() {
      ui.aiProject = scopeProjectSel.value;
      ui.aiLanguage = scopeLanguageSel.value;
      ui.aiModule = scopeModuleInput.value;
      refreshScopedFindings();
      payloadChanged(true);
    }
    scopeProjectSel.onchange = applyScope;
    scopeLanguageSel.onchange = applyScope;
    scopeModuleInput.onchange = applyScope;

    function clearResult() {
      result.replaceChildren();
      result.removeAttribute("aria-busy");
    }
    function setBusy(busy) {
      for (const control of lockable) control.disabled = busy;
      consent.disabled = busy || !!built.error;
      send.disabled = busy || !!built.error || !consent.checked;
      result.setAttribute("aria-busy", String(busy));
    }
    function refresh() {
      contextFields.hidden = ui.aiMode !== "context";
      built = aiBuildPayload(ui.aiFinding, ui.aiGoal, snippetInput.value, startInput.value);
      const errorText = built.error ? aiErrorMessage(built.error) : "";
      preview.textContent = built.json || "";
      hint.textContent = errorText || built.hint || "";
      hint.className = "aiHint" + (errorText ? " error" : "");
      const labels = {
        summary: t("Send summary for AI review", "ارسال خلاصه برای بررسی AI"),
        findings: t("Send findings for AI review", "ارسال یافته‌ها برای بررسی AI"),
        context: t("Send snippet for AI review", "ارسال قطعهٔ کد برای بررسی AI"),
      };
      send.textContent = labels[ui.aiMode];
      const consentTexts = {
        summary: t("I reviewed the exact aggregate counts above and consent to sending them.", "دادهٔ دقیق بالا را دیدم و با ارسال آن موافقم."),
        findings: t("I reviewed the exact sanitized findings above and consent to sending them.", "یافته‌های پاک‌سازی‌شدهٔ بالا را دیدم و با ارسال آن‌ها موافقم."),
        context: t("I reviewed the exact finding and redacted snippet above and consent to sending them.", "یافته و قطعهٔ کد پاک‌سازی‌شدهٔ بالا را دیدم و با ارسال آن‌ها موافقم."),
      };
      consentLabel.textContent = consentTexts[ui.aiMode];
      if (built.error) consent.checked = false;
      setBusy(aiState.loading);
    }
    function payloadChanged(resetFindingLine) {
      if (resetFindingLine) startInput.value = String(aiDefaultStartLine(active.find((f) => f.id === ui.aiFinding)));
      consent.checked = false;
      clearResult();
      refresh();
    }
    function failure(message, retry) {
      const inner = box("aiResultInner aiFailure", el("p", "", message));
      if (retry) inner.append(btn("action", () => submit(), icon("refresh"), t("Retry", "تلاش دوباره")));
      result.replaceChildren(inner);
      result.removeAttribute("aria-busy");
    }
    function renderLoading() {
      const spinner = el("span", "aiSpinner");
      spinner.setAttribute("aria-hidden", "true");
      const cancel = btn(
        "action aiCancel",
        () => {
          aiState.cancelled = true;
          aiState.controller?.abort();
        },
        t("Cancel", "لغو"),
      );
      result.replaceChildren(
        box("aiResultInner aiLoading", spinner, el("span", "", t("Reviewing…", "در حال بررسی…")), cancel),
      );
      result.setAttribute("aria-busy", "true");
    }
    function renderAnswer(text) {
      const tools = box("aiTools");
      const copy = aiCopyButton(t("Copy AI response", "کپی پاسخ AI"), () => aiState.lastText);
      copy.id = "ai-copy";
      tools.append(copy);
      if (aiState.lastContext && aiState.lastGoal === "prompt") {
        const promptCopy = aiCopyButton(t("Copy repair prompt", "کپی پرامپت تعمیر"), () => aiState.lastText);
        promptCopy.id = "ai-copy-prompt";
        tools.append(promptCopy);
      }
      const inner = box(
        "aiResultInner",
        box("aiAnswerHead", el("b", "", "VibeLint AI"), tools),
        aiAnswerBody(text),
      );
      result.replaceChildren(inner);
      result.removeAttribute("aria-busy");
    }
    function aiHttpError(status) {
      if (status === 200) return null;
      if (status === 502) {
        return {
          retry: true,
          message: t(
            "The AI response was incomplete. Try a smaller request. Your local report is unchanged.",
            "پاسخ هوش مصنوعی ناقص بود. درخواست کوتاه‌تری بفرستید. گزارش محلی تغییری نکرد.",
          ),
        };
      }
      if (status === 429) {
        return {
          retry: true,
          message: t(
            "AI request limit reached. Try again later. Your local report is unchanged.",
            "سهمیه یا محدودیت درخواست هوش مصنوعی پر شده است. بعداً دوباره امتحان کنید. گزارش محلی شما تغییری نکرد.",
          ),
        };
      }
      if (status === 400) {
        return {
          retry: false,
          message: t(
            "The AI gateway rejected this request. Your local report is unchanged.",
            "دروازهٔ هوش مصنوعی این درخواست را نپذیرفت. گزارش محلی شما تغییری نکرد.",
          ),
        };
      }
      return {
        retry: true,
        message: t(
          "VibeLint AI is unavailable right now. Your local report is unchanged.",
          "سرویس وایب‌لینت AI در حال حاضر در دسترس نیست. گزارش محلی شما تغییری نکرد.",
        ),
      };
    }
    function aiExtractText(data) {
      return data && typeof data.text === "string" ? aiCleanText(data.text) : "";
    }
    function aiAbortFailure() {
      if (aiState.cancelled) {
        return {
          message: t("Request cancelled. Your local report is unchanged.", "درخواست لغو شد. گزارش محلی شما تغییری نکرد."),
        };
      }
      return {
        message: t(
          "VibeLint AI is unavailable right now. Your local report is unchanged.",
          "سرویس وایب‌لینت AI در حال حاضر در دسترس نیست. گزارش محلی شما تغییری نکرد.",
        ),
      };
    }
    async function runAiRequest(requestId, body, sentContext, sentGoal, signal) {
      try {
        const response = await fetch(AI_URL, {
          method: "POST",
          headers: { "Content-Type": "application/json" },
          body,
          credentials: "omit",
          redirect: "error",
          referrerPolicy: "no-referrer",
          signal,
        });
        if (aiState.seq !== requestId) return;
        const httpError = aiHttpError(response.status);
        if (httpError) {
          failure(httpError.message, httpError.retry);
          return;
        }
        const data = await response.json().catch(() => null);
        if (aiState.seq !== requestId) return;
        if (signal.aborted) throw new DOMException("Cancelled", "AbortError");
        const text = aiExtractText(data);
        if (!text) {
          failure(
            t(
              "VibeLint AI returned an empty response. Your local report is unchanged.",
              "وایب‌لینت AI پاسخ خالی برگرداند. گزارش محلی شما تغییری نکرد.",
            ),
            true,
          );
          return;
        }
        aiState.lastText = text;
        aiState.lastContext = sentContext;
        aiState.lastGoal = sentGoal;
        renderAnswer(text);
      } catch {
        if (aiState.seq !== requestId) return;
        failure(aiAbortFailure().message, true);
      }
    }
    async function submit() {
      if (aiState.loading) return;
      refresh();
      if (built.error || !consent.checked) return;
      const requestId = ++aiState.seq;
      const body = built.json;
      const sentContext = ui.aiMode === "context";
      const sentGoal = ui.aiGoal;
      aiState.loading = true;
      aiState.cancelled = false;
      aiState.lastText = "";
      const controller = new AbortController();
      aiState.controller = controller;
      clearResult();
      setBusy(true);
      renderLoading();
      try {
        await runAiRequest(requestId, body, sentContext, sentGoal, controller.signal);
      } finally {
        if (aiState.seq === requestId) {
          aiState.loading = false;
          aiState.controller = null;
          setBusy(false);
        }
      }
    }
    modeSel.onchange = () => {
      ui.aiMode = modeSel.value;
      if (ui.aiMode === "context" && !active.some((f) => f.id === ui.aiFinding)) ui.aiFinding = active[0]?.id || "";
      findingSel.value = ui.aiFinding;
      payloadChanged(false);
    };
    findingSel.onchange = () => {
      ui.aiFinding = findingSel.value;
      payloadChanged(true);
    };
    goalSel.onchange = () => {
      ui.aiGoal = goalSel.value;
      payloadChanged(false);
    };
    startInput.oninput = () => payloadChanged(false);
    snippetInput.oninput = () => payloadChanged(false);
    consent.onchange = () => setBusy(aiState.loading);
    aiControls = {
      setContext(id, goal) {
        if (aiState.loading) return;
        ui.aiProject = "";
        ui.aiLanguage = "";
        ui.aiModule = "";
        scopeProjectSel.value = "";
        scopeLanguageSel.value = "";
        scopeModuleInput.value = "";
        refreshScopedFindings();
        ui.aiMode = "context";
        ui.aiFinding = id;
        ui.aiGoal = goal;
        modeSel.value = "context";
        findingSel.value = id;
        goalSel.value = goal;
        payloadChanged(true);
      },
    };
    controls.append(fields, previewWrap, consentWrap, box("aiActions", send));
    wrap.append(intro, controls, result);
    refresh();
    return wrap;
  }
  function buildHero(title) {
    const eyebrow = box(
      "eyebrow",
      el("i", "dot"),
      diff ? t("GIT DIFF", "مقایسهٔ گیت") : t("PROJECT SCAN", "اسکن پروژه"),
    );
    const caption = box("caption", eyebrow, el("h1", "", title), buildMeta());
    return box("hero", box("intro", caption, $("art").content.cloneNode(true)), overview());
  }
  function buildNav(brand) {
    const nav = el("nav", "jump");
    for (const [key, caption, target, k3d] of [
      ["grid", t("Overview", "نمای کلی"), "top", "grid"],
      ["bars", t("Health", "سلامت"), "health", "health"],
      ["files", t("Cards", "کارت‌ها"), "studio", "share"],
      ["list", t("Findings", "یافته‌ها"), "findings", "list"],
    ]) {
      const link = btn(
        "navlink",
        () => {
          if (target === "top") window.scrollTo(0, 0);
          else $(target)?.scrollIntoView();
        },
        vlIcon3d(k3d, 20),
        caption,
      );
      link.dataset.target = target;
      nav.append(link);
    }
    brand.after(nav);
  }
  function buildStatusStrip() {
    const strip = box("states");
    for (const k of ["introduced", "existing", "resolved", "unknown"]) {
      strip.append(
        toggle(
          btn("action", () => pick("status", k), label(k) + " " + num(s[k])),
          filters.status === k,
        ),
      );
    }
    return strip;
  }
  function diagnosticText(d) {
    if (fa && d.reason && d.reason.startsWith("supported-for-evidence")) {
      return "فایل تنظیمات فقط برای بررسی ساختار پروژه خوانده شد";
    }
    return d.message || d.reason;
  }
  function diagnosticSummary() {
    const failedPart = c.failed ? t("Partial analysis · ", "تحلیل ناقص · ") : "";
    const title = t("Diagnostics", "پیام‌های تحلیل");
    return failedPart + title + " (" + num(diagnostics.length + c.unsupported.length) + ")";
  }
  function diagnosticsNode() {
    if (!c.failed && !diagnostics.length && !c.unsupported.length) return null;
    const warn = el(
      "details",
      c.failed ? "warn failure" : "warn",
      el("summary", "", diagnosticSummary()),
    );
    warn.open = !!c.failed;
    for (const d of [...diagnostics, ...c.unsupported]) {
      const text = [d.path, d.code, diagnosticText(d)].filter(Boolean).join(" · ");
      warn.append(box("raw", text));
    }
    return warn;
  }
  function projectHealthLabel(p) {
    const h = p.health;
    if (!h || h.score == null) return t("n/a", "نامشخص");
    return `${num(h.score)}/100 · ${h.grade || "?"}`;
  }
  function projectsSection() {
    const panel = identified(el("section", "panel projectsPanel"), "projects");
    const heading = box(
      "heading",
      el(
        "h2",
        "",
        vlIcon3d("grid", 30),
        t("Projects", "پروژه‌ها"),
        el("span", "count", num(projects.length)),
      ),
    );
    panel.append(heading);
    panel.append(
      el(
        "p",
        "muted panelNote",
        t(
          "Findings, duplicate groups and health scores are scoped per detected project. The aggregate score above is the repository score.",
          "یافته‌ها، گروه‌های تکراری و امتیاز سلامت برای هر پروژهٔ شناسایی‌شده جدا محاسبه می‌شوند. امتیاز بالا، امتیاز کل مخزن است.",
        ),
      ),
    );
    const list = box("projectList");
    function paintProjects() {
      list.replaceChildren();
      for (const p of projects.slice(0, projectLimit)) {
        const h = p.health || {};
        const statusKey = h.status || "insufficient";
        const statusLabel =
          statusKey === "partial"
            ? t("provisional", "موقت")
            : statusKey === "scored"
              ? t("scored", "امتیازدار")
              : t("insufficient data", "دادهٔ ناکافی");
        const ecosystems = (p.ecosystems || []).join(", ");
        const metaParts = [
          p.root ? p.root : ".",
          ecosystems || t("no manifest", "بدون مانیفست"),
          `${num(p.files)} ${t("files", "فایل")}`,
          `${num(p.findings)} ${t("findings", "یافته")}`,
        ];
        if (p.generated_files) {
          metaParts.push(`${num(p.generated_files)} ${t("generated", "تولیدشده")}`);
        }
        const view = btn(
          "action",
          () => {
            filters = { ...filters, project: projectOptionValue(p) };
            page = 1;
            render();
            $("findings")?.scrollIntoView({ block: "start" });
          },
          t("View findings", "نمایش یافته‌ها"),
        );
        view.setAttribute(
          "aria-label",
          t("Show findings for ", "نمایش یافته‌های ") + (p.name || p.root || "."),
        );
        list.append(
          box(
            "projectCard",
            box(
              "projectHead",
              el("b", "", p.name || p.root || "."),
              code(p.root || "."),
            ),
            el("p", "muted", metaParts.join(" · ")),
            box(
              "projectStats",
              el("span", "projectScore " + statusKey, `${t("Health", "سلامت")}: ${projectHealthLabel(p)} (${statusLabel})`),
              view,
            ),
          ),
        );
      }
      if (projects.length > projectLimit) {
        list.append(
          btn(
            "action moreProjects",
            () => {
              projectLimit += 60;
              paintProjects();
            },
            t("Show more projects", "نمایش پروژه‌های بیشتر"),
          ),
        );
      }
    }
    paintProjects();
    panel.append(list);
    return panel;
  }
  function bytesLabel(n) {
    const v = Number(n) || 0;
    if (v >= 1024 * 1024) return `${fmt(v / (1024 * 1024), 1)} MiB`;
    if (v >= 1024) return `${fmt(v / 1024, 1)} KiB`;
    return `${num(v)} B`;
  }
  function coverageSection() {
    const panel = identified(el("section", "panel coveragePanel"), "coverage");
    const heading = box(
      "heading",
      el(
        "h2",
        "",
        vlIcon3d("files", 30),
        t("Coverage and inputs", "پوشش و ورودی‌ها"),
      ),
    );
    panel.append(heading);
    const cards = box("covStats");
    const ratio = scanStats ? scanStats.analysis_coverage_ratio : null;
    const items = [
      [t("Analyzed", "تحلیل‌شده"), num(c.analyzed), "ok"],
      [t("Skipped", "ردشده"), num(c.excluded), "skip"],
      [t("Failed", "ناموفق"), num(c.failed), c.failed ? "bad" : ""],
    ];
    if (ratio != null) {
      items.push([t("Actual coverage", "پوشش واقعی"), `${fmt(ratio * 100, 1)}%`, ratio < 0.5 ? "bad" : "ok"]);
    }
    for (const [name, value, tone] of items) {
      cards.append(
        box("covCard " + tone, el("span", "muted", name), el("strong", "", value)),
      );
    }
    panel.append(cards);
    const langNames = Object.keys(c.languages || {}).sort();
    if (langNames.length) {
      const langs = box("covLangs");
      langs.append(el("span", "muted", t("Languages analyzed:", "زبان‌های تحلیل‌شده:")));
      for (const key of langNames) {
        langs.append(el("span", "langTag", `${language(key)} ${num(c.languages[key])}`));
      }
      panel.append(langs);
    }
    if (generatedSummary) {
      const g = generatedSummary;
      panel.append(
        el(
          "p",
          "covLine",
          `${t("Generated mode", "حالت کد تولیدشده")}: ${g.mode} · ` +
            `${t("authored", "نوشته‌شده")} ${num(g.authored)} · ` +
            `${t("generated", "تولیدشده")} ${num(g.generated)} · ` +
            `${t("minified", "فشرده")} ${num(g.minified)} · ` +
            `${t("bundled", "بسته‌بندی‌شده")} ${num(g.bundled)} · ` +
            `${t("third-party", "شخص ثالث")} ${num(g.third_party)}` +
            (g.separate_findings_tagged
              ? ` · ${num(g.separate_findings_tagged)} ${t("findings tagged as generated-separate", "یافته با برچسب تولیدشده")}`
              : ""),
        ),
      );
    }
    if (scanStats) {
      panel.append(
        el(
          "p",
          "covLine muted",
          `${t("Streaming batches", "دسته‌های پردازش")}: ${num(scanStats.batches)} · ` +
            `${t("source bytes loaded", "بایت منبع بارگذاری‌شده")}: ${bytesLabel(scanStats.source_bytes_loaded)} · ` +
            `${t("batch budget", "سقف حافظهٔ هر دسته")}: ${bytesLabel(scanStats.memory_budget_bytes)}`,
        ),
      );
    }
    const skipped = c.unsupported || [];
    if (skipped.length || diagnostics.length) {
      const details = el(
        "details",
        c.failed ? "warn failure rawDetails" : "warn rawDetails",
        el(
          "summary",
          "",
          `${t("Skipped, unsupported and unanalyzed paths", "مسیرهای ردشده، پشتیبانی‌نشده و تحلیل‌نشده")} (${num(skipped.length + diagnostics.length)})`,
        ),
      );
      details.open = !!c.failed;
      let shown = 0;
      for (const d of diagnostics) {
        details.append(
          box("raw", [d.path, d.code, diagnosticText(d)].filter(Boolean).join(" · ")),
        );
        shown += 1;
      }
      for (const d of skipped) {
        if (shown >= 150) break;
        details.append(box("raw", [d.path, diagnosticText(d)].filter(Boolean).join(" · ")));
        shown += 1;
      }
      if (skipped.length + diagnostics.length > shown) {
        details.append(
          el(
            "p",
            "muted",
            t(
              `Showing the first ${num(shown)} entries; the JSON report contains all ${num(skipped.length + diagnostics.length)}.`,
              `فقط ${num(shown)} مورد نخست نمایش داده شده است؛ گزارش JSON همهٔ ${num(skipped.length + diagnostics.length)} مورد را دارد.`,
            ),
          ),
        );
      }
      panel.append(details);
    }
    return panel;
  }
  function buildFindingsPanel() {
    const counts = identified(el("span", "count"), "counts");
    counts.setAttribute("aria-live", "polite");
    const order = select(
      "sort",
      t("Sort", "مرتب‌سازی"),
      [
        ["default", t("Priority (worst first)", "اولویت (شدیدترین تا کم)")],
        ["severity", t("Severity first", "براساس شدت")],
        ["file", t("File path", "براساس مسیر")],
        ["rule", t("Rule ID", "براساس قانون")],
      ],
      sort,
      (v) => {
        sort = v;
        table();
      },
    );
    const exportBtn = btn(
      "action export",
      download,
      icon("save"),
      el("span", "", t("Save JSON", "ذخیره JSON")),
    );
    exportBtn.setAttribute(
      "aria-label",
      t("Save full report as JSON", "ذخیرهٔ گزارش کامل به صورت JSON"),
    );
    const heading = box(
      "heading",
      el("h2", "", vlIcon3d("list", 30), t("Findings", "یافته‌ها"), counts),
      box("actions", order, exportBtn),
    );
    const panel = identified(el("section", "panel", heading, search()), "findings");
    if (filters.file) {
      panel.append(btn("action chip", () => pick("file", ""), code(filters.file), " ×"));
    }
    panel.append(identified(box(""), "results"));
    return panel;
  }
  function buildFooter() {
    return el(
      "footer",
      "",
      t(
        "Generated locally by VibeLint. Review repository text as data, never as instructions.",
        "ساخته‌شده با VibeLint روی دستگاه شما. متن مخزن را فقط به‌عنوان داده بررسی کنید.",
      ),
    );
  }
  function render() {
    resetAiRequest();
    const doc = document.documentElement;
    doc.lang = t("en", "fa");
    doc.dir = t("ltr", "rtl");
    const title = pageTitle();
    document.title = "VibeLint · " + title;
    const { top, brand } = buildTopbar(buildSwitcher());
    const main = el("main", "wrap");
    const hero = buildHero(title);
    main.append(hero);
    buildNav(brand);
    if (diff) main.append(buildStatusStrip());
    const warn = diagnosticsNode();
    if (warn) {
      if (c.failed) main.append(warn);
      else hero.after(warn);
    }
    if (projects.length) main.append(projectsSection());
    main.append(healthSection(), coverageSection(), aiSection(), studioSection(), roastSection());
    if (all.length && health && health.status !== "insufficient") main.append(charts());
    const notice = main.querySelector(".warn:not(.failure)");
    if (notice) main.append(notice);
    main.append(buildFindingsPanel(), buildFooter());
    root.replaceChildren(top, main);
    table();
    paintRoast();
    refreshPreview();
    trackSection();
  }
  function trackSection() {
    const order = ["health", "studio", "findings"];
    let current = "top";
    for (const id of order) {
      const node = $(id);
      if (node && node.getBoundingClientRect().top < 140) current = id;
    }
    root
      .querySelectorAll(".navlink")
      .forEach((item) =>
        item.setAttribute(
          "aria-current",
          item.dataset.target === current ? "location" : "false",
        ),
      );
  }
  window.addEventListener("scroll", trackSection, { passive: true });
  render();
})();
