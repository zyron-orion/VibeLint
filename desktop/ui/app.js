"use strict";
const $ = (id) => document.getElementById(id);
const api = window.__TAURI__;

const TEXT = {
  en: {
    eyebrow: "Local code review",
    title: "Analyze a folder or archive.",
    intro: "Find unused code, duplicate logic and complex functions. Archives are inspected safely and removed from this computer after the report is built.",
    chooseTitle: "Choose what to analyze",
    openFolder: "Open Folder",
    openFolderHint: "Choose a project directory on this computer",
    openArchive: "Open Archive",
    openArchiveHint: "ZIP, 7z, TAR, GZ and more",
    dropTitle: "Drag & Drop",
    dropHint: "Drop one project folder or archive here",
    actionIdle: "Analyze and build report",
    actionBusy: "Analyzing…",
    cancel: "Cancel",
    canceling: "Cancelling…",
    again: "Open dashboard",
    inspecting: "Inspecting target…",
    privacy: "Scans run offline on this computer. Only a native file picker or a drop chooses what to inspect.",
    previewFolder: "Project folder",
    previewArchive: "Archive",
    format: "Format",
    files: "Files",
    directories: "Directories",
    languages: "Languages",
    roots: "Projects",
    skipped: "Skipped entries",
    archiveSize: "Archive size",
    extractedSize: "Estimated extracted size",
    warnings: "Warnings",
    none: "none",
    filesAnalyzed: (a) => `${a} files analyzed`,
    findings: (n) => `${n} findings`,
    failed: (n) => `${n} failed`,
    modeLabel: "Analysis mode",
    modeSmart: "Smart (recommended)",
    modeFull: "Full",
    modeCustom: "Custom",
    modeHintSmart: "Smart excludes tests, fixtures, benchmarks, samples, generated reports and third-party trees from the main score while keeping them visible in the report.",
    modeHintFull: "Full analyzes every supported file, including generated output and tests.",
    modeHintCustom: "Custom uses the comma-separated include globs below. Leave empty to include all supported files.",
    includeLabel: "Include globs (comma separated)",
    memoryLabel: "Memory budget per batch",
    threadsLabel: "Parser threads",
    recentTitle: "Recent analyses",
    recentCount: (n) => `${n} saved on this device`,
    recentEmpty: "No saved analyses yet. After your first scan, recent projects and a real health trend appear here.",
    trendLabel: "Health score trend across saved analyses",
    trendSingle: "Analyze another project to start a health trend.",
    score: "Health",
    notScored: "not scored",
    inspectSaved: "Inspect again",
    themeLight: "Light",
    themeDark: "Dark",
    themeLabel: "Toggle dark mode",
    eta: "remaining",
    rate: "files/s",
    modeShort: { smart: "Smart", full: "Full", custom: "Custom" },
  },
  fa: {
    eyebrow: "بازبینی محلی کد",
    title: "پوشه یا فایل فشرده را تحلیل کنید.",
    intro: "کد استفاده‌نشده، منطق تکراری و توابع پیچیده را پیدا کنید. فایل‌های فشرده با امنیت بررسی و پس از ساخت گزارش از این رایانه پاک می‌شوند.",
    chooseTitle: "انتخاب ورودی تحلیل",
    openFolder: "انتخاب پوشه",
    openFolderHint: "یک پوشهٔ پروژه روی این رایانه انتخاب کنید",
    openArchive: "انتخاب فایل فشرده",
    openArchiveHint: "ZIP، 7z، TAR، GZ و بیشتر",
    dropTitle: "کشیدن و رها کردن",
    dropHint: "یک پوشهٔ پروژه یا فایل فشرده را اینجا رها کنید",
    actionIdle: "تحلیل و ساخت گزارش",
    actionBusy: "در حال تحلیل…",
    cancel: "لغو",
    canceling: "در حال لغو…",
    again: "باز کردن داشبورد",
    inspecting: "در حال بررسی ورودی…",
    privacy: "اسکن‌ها به‌صورت آفلاین روی این رایانه اجرا می‌شوند. ورودی فقط با انتخابگر بومی فایل یا رها کردن انتخاب می‌شود.",
    previewFolder: "پوشهٔ پروژه",
    previewArchive: "فایل فشرده",
    format: "قالب",
    files: "فایل",
    directories: "پوشه",
    languages: "زبان‌ها",
    roots: "پروژه‌ها",
    skipped: "ورودی‌های ردشده",
    archiveSize: "حجم فشرده",
    extractedSize: "حجم تقریبی استخراج‌شده",
    warnings: "هشدارها",
    none: "ندارد",
    filesAnalyzed: (a) => `${a} فایل تحلیل شد`,
    findings: (n) => `${n} یافته`,
    failed: (n) => `${n} ناموفق`,
    modeLabel: "حالت تحلیل",
    modeSmart: "هوشمند (پیشنهادی)",
    modeFull: "کامل",
    modeCustom: "سفارشی",
    modeHintSmart: "حالت هوشمند تست‌ها، فیکسچرها، بنچمارک‌ها، نمونه‌ها، گزارش‌های تولیدشده و کتابخانه‌های شخص ثالث را از امتیاز اصلی جدا می‌کند و در گزارش نشان می‌دهد.",
    modeHintFull: "حالت کامل تمام فایل‌های پشتیبانی‌شده از جمله خروجی‌های تولیدشده و تست‌ها را تحلیل می‌کند.",
    modeHintCustom: "حالت سفارشی از الگوهای include زیر استفاده می‌کند. خالی گذاشتن آن یعنی همهٔ فایل‌های پشتیبانی‌شده.",
    includeLabel: "الگوهای include (با ویرگول)",
    memoryLabel: "محدودیت حافظهٔ هر دسته",
    threadsLabel: "تعداد هسته‌های پردازش",
    recentTitle: "تحلیل‌های اخیر",
    recentCount: (n) => `${n} مورد روی این دستگاه`,
    recentEmpty: "هنوز تحلیلی ذخیره نشده است. پس از نخستین اسکن، پروژه‌های اخیر و نمودار واقعی روند سلامت اینجا نمایش داده می‌شوند.",
    trendLabel: "روند امتیاز سلامت در تحلیل‌های ذخیره‌شده",
    trendSingle: "برای شروع نمودار روند سلامت، پروژهٔ دیگری را تحلیل کنید.",
    score: "سلامت",
    notScored: "بدون امتیاز",
    inspectSaved: "بررسی دوباره",
    themeLight: "روشن",
    themeDark: "تاریک",
    themeLabel: "تغییر حالت تاریک",
    eta: "باقی‌مانده",
    rate: "فایل بر ثانیه",
    modeShort: { smart: "هوشمند", full: "کامل", custom: "سفارشی" },
  },
};

const ERRORS = {
  folder: [
    "Choose one readable project folder, not a drive or a single file.",
    "یک پوشهٔ پروژهٔ خوانا انتخاب کنید؛ نه درایو و نه یک فایل تنها.",
  ],
  config: [
    "Check the vibelint.toml file in this project.",
    "فایل vibelint.toml این پروژه را بررسی کنید.",
  ],
  save: [
    "Could not save the local report.",
    "ذخیرهٔ گزارش محلی ممکن نشد.",
  ],
  empty: [
    "No supported source files were found. Choose another folder or archive.",
    "هیچ فایل منبع پشتیبانی‌شده‌ای پیدا نشد. پوشه یا فایل فشردهٔ دیگری انتخاب کنید.",
  ],
  browser: [
    "The report was saved, but it could not open automatically. Use Open dashboard.",
    "گزارش ذخیره شد اما خودکار باز نشد. از «باز کردن داشبورد» استفاده کنید.",
  ],
  scan: [
    "Could not analyze this target. Try again or choose another target.",
    "تحلیل این ورودی ممکن نشد. دوباره تلاش کنید یا ورودی دیگری انتخاب کنید.",
  ],
  busy: [
    "Another analysis is already running. Wait for it to finish or cancel it first.",
    "تحلیل دیگری در حال اجراست. تا پایان آن صبر کنید یا ابتدا آن را لغو کنید.",
  ],
  cancelled: [
    "Analysis cancelled. No report was written and temporary files were removed.",
    "تحلیل لغو شد. گزارشی نوشته نشد و فایل‌های موقت پاک شدند.",
  ],
  cleanup: [
    "Could not remove the temporary extracted files. Check the temporary folder permissions.",
    "پاک کردن فایل‌های موقت استخراج‌شده ممکن نشد. دسترسی پوشهٔ موقت را بررسی کنید.",
  ],
  multiple: [
    "Drop exactly one folder or archive.",
    "فقط یک پوشه یا فایل فشرده را رها کنید.",
  ],
  path: [
    "The selected path is missing or is not a folder or regular file.",
    "مسیر انتخاب‌شده وجود ندارد یا پوشه یا فایل معمولی نیست.",
  ],
  "archive-invalid": [
    "This file does not match a supported archive signature.",
    "امضای این فایل با هیچ قالب فشردهٔ پشتیبانی‌شده تطابق ندارد.",
  ],
  "archive-corrupted": [
    "This archive looks incomplete or corrupted.",
    "این فایل فشرده ناقص یا آسیب‌دیده به نظر می‌رسد.",
  ],
  "archive-encrypted": [
    "Password-protected archives are not supported. Remove the password or extract the archive manually.",
    "فایل‌های فشردهٔ رمزدار پشتیبانی نمی‌شوند. رمز را بردارید یا فایل را دستی استخراج کنید.",
  ],
  "archive-unsupported": [
    "This archive format or compression method is not supported. RAR is detected but cannot be extracted; convert it to ZIP or 7z.",
    "این قالب یا روش فشرده‌سازی پشتیبانی نمی‌شود. RAR شناسایی می‌شود اما استخراج نمی‌شود؛ آن را به ZIP یا 7z تبدیل کنید.",
  ],
  "archive-limit": [
    "The archive exceeds a safety limit: size, entries, expansion ratio, nesting depth or path length.",
    "فایل فشرده از محدودیت ایمنی فراتر رفت: حجم، تعداد ورودی، نسبت فشرده‌سازی، عمق تودرتویی یا طول مسیر.",
  ],
  "archive-unsafe": [
    "The archive contains unsafe paths or entry types and was rejected.",
    "فایل فشرده مسیر یا نوع ورودی ناامن دارد و رد شد.",
  ],
  "archive-empty": [
    "The archive is empty.",
    "فایل فشرده خالی است.",
  ],
  "archive-io": [
    "The archive could not be read. Check permissions, free disk space and the temporary folder.",
    "خواندن فایل فشرده ممکن نشد. دسترسی‌ها، فضای آزاد دیسک و پوشهٔ موقت را بررسی کنید.",
  ],
  unknown: [
    "Unexpected error. Try again.",
    "خطای پیش‌بینی‌نشده. دوباره تلاش کنید.",
  ],
};

const PHASES = {
  share: ["Checking files", "در حال بررسی فایل‌ها"],
  validating: ["Validating", "اعتبارسنجی"],
  reading: ["Reading archive", "خواندن فایل فشرده"],
  discovering: ["Discovering files", "کشف فایل‌ها"],
  preparing: ["Preparing scan", "آماده‌سازی تحلیل"],
  indexing: ["Indexing", "نمایه‌سازی"],
  analyzing: ["Analyzing source", "تحلیل کد"],
  duplicates: ["Checking duplicates", "بررسی کدهای تکراری"],
  generating: ["Building report", "ساخت گزارش"],
  cleaning: ["Cleaning up", "پاک‌سازی"],
  completed: ["Completed", "پایان"],
};

const state = {
  sharing: false,
  shareResult: null,
  fa: false,
  targetPath: "",
  preview: null,
  busy: false,
  inspecting: false,
  canceling: false,
  error: "",
  notice: "",
  result: null,
  progress: null,
  inspectSeq: 0,
  reselect: false,
  history: [],
  theme: "light",
};

try {
  const storedTheme = localStorage.getItem("theme");
  if (storedTheme === "dark" || storedTheme === "light") state.theme = storedTheme;
} catch {}

try {
  const stored = localStorage.getItem("language");
  if (stored === "fa" || stored === "en") state.fa = stored === "fa";
  else state.fa = (navigator.language || "").startsWith("fa");
} catch {
  state.fa = (navigator.language || "").startsWith("fa");
}

const t = (key) => (state.fa ? TEXT.fa[key] : TEXT.en[key]);
const n = (value) => Number(value || 0).toLocaleString(state.fa ? "fa-IR" : "en");
const knownError = (code) => (Object.hasOwn(ERRORS, code) ? code : "unknown");

function bytes(value) {
  const v = Number(value || 0);
  if (v >= 1024 * 1024 * 1024) return `${(v / (1024 * 1024 * 1024)).toFixed(2)} GB`;
  if (v >= 1024 * 1024) return `${(v / (1024 * 1024)).toFixed(1)} MB`;
  if (v >= 1024) return `${(v / 1024).toFixed(1)} KB`;
  return `${v} B`;
}

function langLabel(key) {
  return (
    {
      typescript: "TypeScript",
      javascript: "JavaScript",
      jsx: "JSX",
      tsx: "TSX",
      vue: "Vue",
      svelte: "Svelte",
      html: "HTML",
      css: "CSS",
      json: "JSON",
      yaml: "YAML",
      toml: "TOML",
      xml: "XML",
      markdown: "Markdown",
      dockerfile: "Dockerfile",
      csharp: "C#",
      cpp: "C++",
      powershell: "PowerShell",
    }[key] || key.charAt(0).toUpperCase() + key.slice(1)
  );
}

function addCell(grid, label, value) {
  if (value == null || value === "") return;
  const cell = document.createElement("div");
  cell.className = "metaCell";
  const dt = document.createElement("span");
  dt.className = "metaLabel";
  dt.textContent = label;
  const dd = document.createElement("span");
  dd.className = "metaValue";
  dd.textContent = value;
  cell.append(dt, dd);
  grid.append(cell);
}

function renderPreview() {
  const section = $("preview");
  const preview = state.preview;
  section.hidden = !preview;
  if (!preview) return;
  $("preview-kind").textContent =
    preview.kind === "archive" ? t("previewArchive") : t("previewFolder");
  $("preview-name").textContent = preview.name || "";
  const grid = $("preview-grid");
  grid.replaceChildren();
  if (preview.kind === "archive") {
    addCell(grid, t("format"), String(preview.format || "").toUpperCase());
    if (preview.compressed_size != null) addCell(grid, t("archiveSize"), bytes(preview.compressed_size));
    if (preview.uncompressed_size != null) {
      addCell(
        grid,
        t("extractedSize"),
        `${preview.uncompressed_is_estimate ? "≈ " : ""}${bytes(preview.uncompressed_size)}`,
      );
    }
  } else {
    addCell(grid, t("format"), "folder");
  }
  addCell(grid, t("files"), n(preview.files));
  if (preview.kind === "archive") addCell(grid, t("directories"), n(preview.directories));
  const langs = Object.entries(preview.languages || {})
    .sort((a, b) => b[1] - a[1] || a[0].localeCompare(b[0]))
    .slice(0, 8)
    .map(([k, v]) => `${langLabel(k)} (${n(v)})`);
  if (langs.length) addCell(grid, t("languages"), langs.join(" · "));
  const roots = (preview.project_roots || []).slice(0, 6);
  if (roots.length) addCell(grid, t("roots"), roots.join(" · "));
  if (preview.skipped_entries) addCell(grid, t("skipped"), n(preview.skipped_entries));
  const warnBox = $("preview-warnings");
  const warnings = preview.warnings || [];
  warnBox.hidden = warnings.length === 0;
  warnBox.replaceChildren();
  for (const w of warnings.slice(0, 4)) {
    const line = document.createElement("div");
    line.textContent = w;
    warnBox.append(line);
  }
  $("preview-path").textContent = preview.path || state.targetPath || "";
}

function phaseLabel(phase) {
  const entry = PHASES[phase];
  if (!entry) return phase || "";
  return state.fa ? entry[1] : entry[0];
}

function renderProgress() {
  const card = $("progress");
  const p = state.busy ? state.progress : null;
  card.hidden = !p;
  if (!p) return;
  $("progress-phase").textContent = phaseLabel(p.phase);
  const total = p.total == null ? 0 : Number(p.total);
  const current = Number(p.current || 0);
  const count = $("progress-count");
  count.textContent = total > 0 ? `${n(Math.min(current, total))} / ${n(total)}` : current > 0 ? n(current) : "";
  const track = $("progress-track");
  const bar = $("progress-bar");
  if (total > 0) {
    const pct = Math.max(0, Math.min(100, Math.round((current / total) * 100)));
    track.classList.remove("indeterminate");
    track.setAttribute("aria-valuenow", String(pct));
    bar.style.width = `${pct}%`;
  } else {
    track.classList.add("indeterminate");
    track.removeAttribute("aria-valuenow");
    bar.style.width = "";
  }
  const metrics = $("progress-metrics");
  const parts = [];
  const rate = p.files_per_second != null ? Number(p.files_per_second) : 0;
  if (rate > 0) parts.push(`${rate.toLocaleString(state.fa ? "fa-IR" : "en", { maximumFractionDigits: 1 })} ${t("rate")}`);
  if (p.eta_seconds != null) parts.push(`${t("eta")} ${durationLabel(Number(p.eta_seconds))}`);
  metrics.textContent = parts.join(" · ");
  $("progress-detail").textContent = p.message || p.path || "";
}

function durationLabel(seconds) {
  const value = Math.max(0, Math.round(Number(seconds) || 0));
  if (value < 60) return state.fa ? `${n(value)} ثانیه` : `${value}s`;
  const min = Math.floor(value / 60);
  const sec = value % 60;
  return state.fa ? `${n(min)} دقیقه ${n(sec)} ثانیه` : `${min}m ${sec}s`;
}

function changeTask(sharing) {
  if (state.busy || state.inspecting || state.sharing === sharing) return;
  state.sharing = sharing;
  clearResult();
  if (state.targetPath) selectPath(state.targetPath);
  else render();
}
$("codeMode").onclick = () => changeTask(false);
$("shareMode").onclick = () => changeTask(true);

function renderShare(locked) {
  const fa = state.fa;
  const active = state.sharing;
  $("codeMode").textContent = fa ? "تحلیل کد" : "Code review";
  $("shareLabel").textContent = fa ? "بررسی قبل از ارسال" : "Pre-share check";
  for (const id of ["codeMode", "shareMode"]) {
    $(id).disabled = locked;
    $(id).setAttribute("aria-pressed", String((id === "shareMode") === active));
  }
  $("main").classList.toggle("sharing", active);
  $("sharePath").hidden = !active || !state.targetPath;
  $("sharePath").textContent = active ? state.targetPath : "";
  $("shareResult").hidden = !active || !state.shareResult;
  const groups = $("shareGroups");
  groups.replaceChildren();
  if (!active) return;
  $("eyebrow").textContent = fa ? "بررسی آفلاین" : "Offline check";
  $("title").textContent = fa ? "پروژه آمادهٔ ارسال است؟" : "Ready to share your project?";
  $("intro").textContent = fa ? "پوشه یا آرشیو را برای پیدا کردن کلیدهای محرمانه و فایل‌های اضافی بررسی کنید." : "Check a folder or archive for exposed credentials and unnecessary files.";
  $("action").textContent = state.busy ? phaseLabel("share") : fa ? "شروع بررسی" : "Check before sharing";
  $("privacy").textContent = fa ? "هیچ فایلی تغییر نمی‌کند یا ارسال نمی‌شود. نتیجه در سابقه ذخیره نمی‌شود." : "No files are changed or uploaded. Results stay out of history.";
  if (!state.shareResult) return;
  const {report, descriptions} = state.shareResult;
  const {light, summary:s, findings} = report;
  $("shareResult").dataset.light = light;
  $("verdict").textContent = {
    red: fa ? "فعلاً ارسال نکنید" : "Do not share yet",
    yellow: fa ? "قبل از ارسال بازبینی کنید" : "Review before sharing",
    green: fa ? "مورد مشکوکی پیدا نشد" : "No suspicious items found",
  }[light];
  $("shareCounts").textContent = fa
    ? `${n(s.files_checked)} فایل بررسی شد  ·  محتوای ${n(s.files_content_scanned)} فایل خوانده شد  ·  ${n(s.findings)} یافته`
    : `${n(s.files_checked)} files checked  ·  ${n(s.files_content_scanned)} content scans  ·  ${n(s.findings)} findings`;
  $("shareWarning").hidden = !s.truncated && !s.coverage_gaps;
  $("shareWarning").textContent = fa ? "پوشش بررسی یا فهرست نتایج کامل نیست. هشدارها را بخوانید." : "Coverage or results are incomplete. Check the warnings.";
  $("shareNote").textContent = fa ? "این بررسی تضمین امنیت نیست. بعد از اصلاح، همان فایل یا پوشه‌ای را که می‌فرستید دوباره بررسی کنید." : "This check cannot guarantee safety. After any changes, recheck the exact folder or archive you plan to send.";
  for (const [action,label] of [
    ["clean",fa ? "اطلاعات حساس را پاک کنید و کلیدهای افشاشده را عوض کنید" : "Remove sensitive values and rotate exposed keys"],
    ["remove",fa ? "از نسخهٔ ارسالی کنار بگذارید" : "Exclude from the shared copy"],
    ["review",fa ? "نیاز به بازبینی" : "Review manually"],
  ]) {
    const items = findings.filter(f => f.action === action);
    if (!items.length) continue;
    const section = document.createElement("details");
    section.open = true;
    const heading = document.createElement("summary");
    heading.textContent = label + " (" + n(items.length) + ")";
    section.append(heading);
    for (const f of items) {
      const row = document.createElement("div");
      const path = document.createElement("code");
      path.dir = "ltr";
      path.textContent = f.path + (f.line ? "#" + f.line : "");
      const message = document.createElement("span");
      message.textContent = (fa && descriptions[f.rule]) || f.message;
      row.append(path, message);
      section.append(row);
    }
    groups.append(section);
  }
}

function render() {
  const lang = state.fa ? "fa" : "en";
  document.documentElement.lang = lang;
  document.documentElement.dir = state.fa ? "rtl" : "ltr";
  for (const code of ["fa", "en"]) {
    $(code).setAttribute("aria-pressed", String(code === lang));
    $(code).disabled = state.busy;
  }
  const native = !!(api && api.core && api.core.invoke);
  const locked = state.busy || state.inspecting;
  const themeButton = $("theme");
  document.documentElement.dataset.theme = state.theme;
  document.documentElement.style.colorScheme = state.theme;
  themeButton.textContent = state.theme === "dark" ? t("themeLight") : t("themeDark");
  themeButton.setAttribute("aria-label", t("themeLabel"));
  themeButton.title = t("themeLabel");
  themeButton.setAttribute("aria-pressed", String(state.theme === "dark"));
  themeButton.disabled = state.busy;
  const modeLabels = [t("modeSmart"), t("modeFull"), t("modeCustom")];
  ["smart", "full", "custom"].forEach((value, i) => {
    const option = $("scan-mode").querySelector(`option[value="${value}"]`);
    if (option) option.textContent = modeLabels[i];
  });
  $("mode-label").textContent = t("modeLabel");
  $("scan-mode").disabled = locked;
  $("include-label").textContent = t("includeLabel");
  $("include-wrap").hidden = $("scan-mode").value !== "custom";
  $("include-patterns").disabled = locked;
  $("memory-label").textContent = t("memoryLabel");
  $("memory-mb").disabled = locked;
  $("threads-label").textContent = t("threadsLabel");
  $("threads").disabled = locked;
  const mode = $("scan-mode").value;
  $("mode-hint").textContent = mode === "smart" ? t("modeHintSmart") : mode === "full" ? t("modeHintFull") : t("modeHintCustom");
  $("limit-label").textContent = state.fa ? "سقف آرشیو (تعداد فایل و حجم استخراج)" : "Archive limits (files and extracted size)";
  $("profile").disabled = locked;
  $("recent-title").textContent = t("recentTitle");
  $("eyebrow").textContent = t("eyebrow");
  $("title").textContent = t("title");
  $("intro").textContent = t("intro");
  $("choose-title").textContent = t("chooseTitle");
  $("open-folder").textContent = t("openFolder");
  $("open-folder-hint").textContent = t("openFolderHint");
  $("open-archive").textContent = t("openArchive");
  $("open-archive-hint").textContent = t("openArchiveHint");
  $("drop-title").textContent = t("dropTitle");
  $("drop-hint").textContent = t("dropHint");
  $("dropzone").setAttribute("aria-label", `${t("dropTitle")}: ${t("dropHint")}`);
  $("choose-folder").disabled = !native || locked;
  $("choose-archive").disabled = !native || locked;
  const paired = !state.sharing && $("pair").checked;
  $("pairLabel").textContent = state.fa ? "مقایسه با نسخهٔ قبلی" : "Compare with a previous version";
  $("rememberLabel").textContent = state.fa ? "ذخیرهٔ مسیر و نتیجه در این دستگاه" : "Save path and result on this device";
  $("erasePaths").textContent = state.fa ? "پاک کردن سابقه" : "Clear history";
  $("prevFolder").textContent = state.fa ? "پوشهٔ قبلی" : "Previous folder";
  $("prevArchive").textContent = state.fa ? "آرشیو قبلی" : "Previous archive";
  $("previous").hidden = !paired;
  $("prevPath").textContent = state.baseline === state.targetPath && state.baseline
    ? (state.fa ? "نسخهٔ قبلی باید متفاوت باشد." : "Choose a different previous version.")
    : state.baseline || (state.fa ? "نسخهٔ قبلی را انتخاب کنید." : "Choose a previous version.");
  for (const id of ["pair","savePaths","prevFolder","prevArchive","erasePaths"]) $(id).disabled = !native || locked;
  $("go").disabled = !native || locked || !state.targetPath || (paired && (!state.baseline || state.baseline === state.targetPath));
  $("go").classList.toggle("busy", state.busy);
  $("action").textContent = state.busy ? t("actionBusy") : t("actionIdle");
  $("cancel").hidden = !state.busy;
  $("cancel").disabled = state.canceling;
  $("cancel").textContent = state.canceling ? t("canceling") : t("cancel");
  $("main").setAttribute("aria-busy", String(state.busy || state.inspecting));
  renderPreview();
  renderProgress();

  const status = $("status");
  let message = "";
  let isError = false;
  if (state.error) {
    const pair = ERRORS[knownError(state.error)] || ERRORS.unknown;
    message = state.fa ? pair[1] : pair[0];
    isError = true;
  } else if (state.inspecting) {
    message = t("inspecting");
  } else if (state.notice) {
    const pair = ERRORS[knownError(state.notice)] || ERRORS.unknown;
    message = state.fa ? pair[1] : pair[0];
  } else if (state.result) {
    const r = state.result;
    message = `${t("filesAnalyzed")(n(r.analyzed))} · ${t("findings")(n(r.findings))}`;
    if (r.failed) message += ` · ${t("failed")(n(r.failed))}`;
  }
  status.textContent = message;
  status.classList.toggle("error", isError);

  const result = $("result");
  result.hidden = !state.result;
  if (state.result) {
    const r = state.result;
    let summary = `${t("filesAnalyzed")(n(r.analyzed))} · ${t("findings")(n(r.findings))}`;
    if (r.failed) summary += ` · ${t("failed")(n(r.failed))}`;
    if (typeof r.health_score === "number") summary += ` · ${t("score")} ${n(r.health_score)}/100`;
    $("result-summary").textContent = summary;
    $("again").textContent = t("again");
    $("path").textContent = state.result.report || "";
  }
  $("privacy").textContent = t("privacy");
  renderRecent();
  renderShare(locked);
}

function includePatterns() {
  return String($("include-patterns").value || "")
    .split(/[,\n]/)
    .map((s) => s.trim())
    .filter(Boolean)
    .slice(0, 40);
}

function scanArgs() {
  const threadValue = $("threads").value;
  return {
    mode: $("scan-mode").value,
    include: includePatterns(),
    languages: [],
    memoryMb: Number($("memory-mb").value) || 64,
    threads: threadValue ? Number(threadValue) : null,
  };
}

function renderTrend() {
  const wrap = $("trend");
  const scored = state.history.filter((item) => typeof item.health_score === "number");
  if (scored.length < 2) {
    wrap.hidden = true;
    wrap.replaceChildren();
    return;
  }
  wrap.hidden = false;
  wrap.replaceChildren();
  const note = document.createElement("p");
  note.className = "trendNote";
  note.textContent = t("trendLabel");
  const ns = "http://www.w3.org/2000/svg";
  const svg = document.createElementNS(ns, "svg");
  svg.setAttribute("viewBox", "0 0 560 160");
  svg.setAttribute("class", "trendChart");
  svg.setAttribute("role", "img");
  svg.setAttribute("aria-label", t("trendLabel"));
  const w = 560, h = 160, l = 38, r = 18, top = 14, bottom = 26;
  const vals = scored.map((s) => s.health_score);
  const max = Math.max(100, ...vals);
  const min = Math.min(0, ...vals);
  const x = (i) => l + (i * (w - l - r)) / (scored.length - 1);
  const y = (v) => top + ((max - v) * (h - top - bottom)) / (max - min || 1);
  for (const tick of [min, (min + max) / 2, max]) {
    const line = document.createElementNS(ns, "line");
    for (const [key, val] of [["x1", l], ["x2", w - r], ["y1", y(tick)], ["y2", y(tick)]]) line.setAttribute(key, String(val));
    line.setAttribute("class", "trendGrid");
    svg.append(line);
    const label = document.createElementNS(ns, "text");
    label.setAttribute("x", "2");
    label.setAttribute("y", String(y(tick) + 4));
    label.setAttribute("class", "trendAxis");
    label.textContent = String(Math.round(tick));
    svg.append(label);
  }
  const path = document.createElementNS(ns, "path");
  path.setAttribute("d", scored.map((s, i) => `${i ? "L" : "M"}${x(i).toFixed(1)} ${y(s.health_score).toFixed(1)}`).join(" "));
  path.setAttribute("class", "trendLine");
  svg.append(path);
  scored.forEach((s, i) => {
    const dot = document.createElementNS(ns, "circle");
    dot.setAttribute("cx", String(x(i)));
    dot.setAttribute("cy", String(y(s.health_score)));
    dot.setAttribute("r", "4");
    dot.setAttribute("class", "trendDot");
    const title = document.createElementNS(ns, "title");
    title.textContent = `${s.name}: ${s.health_score}/100`;
    dot.append(title);
    svg.append(dot);
  });
  wrap.append(note, svg);
}

function renderRecent() {
  const list = $("recent-list");
  if (!list) return;
  list.replaceChildren();
  const items = Array.isArray(state.history) ? state.history.slice(-20) : [];
  $("erasePaths").hidden = items.length === 0;
  $("recent-count").textContent = t("recentCount")(items.length);
  if (!items.length) {
    const empty = document.createElement("p");
    empty.className = "muted recentEmpty";
    empty.textContent = t("recentEmpty");
    list.append(empty);
    renderTrend();
    return;
  }
  const ordered = [...items].reverse();
  const scored = ordered.filter((item) => typeof item.health_score === "number");
  if (scored.length === 1) {
    const p = document.createElement("p");
    p.className = "muted recentEmpty";
    p.textContent = t("trendSingle");
    list.append(p);
  }
  const grid = document.createElement("div");
  grid.className = "recentGrid";
  for (const item of ordered.slice(0, 10)) {
    const card = document.createElement("button");
    card.type = "button";
    card.className = "recentItem";
    card.disabled = state.busy || state.inspecting;
    card.title = item.path || "";
    card.setAttribute("aria-label", `${t("inspectSaved")}: ${item.name || ""}`);
    card.onclick = () => selectPath(item.path);
    const top = document.createElement("span");
    top.className = "recentTop";
    const name = document.createElement("strong");
    name.textContent = item.name || "project";
    const score = document.createElement("span");
    score.className = "recentScore" + (typeof item.health_score === "number" ? "" : " na");
    score.textContent = typeof item.health_score === "number" ? `${n(item.health_score)}/100` : t("notScored");
    top.append(name, score);
    const meta = document.createElement("span");
    meta.className = "recentMeta";
    const modeName = (t("modeShort") && t("modeShort")[item.mode]) || item.mode || "";
    const date = item.at ? new Date(item.at * 1000).toLocaleDateString(state.fa ? "fa-IR" : "en", { year: "numeric", month: "short", day: "numeric" }) : "";
    meta.textContent = [modeName, `${n(item.findings)} ${state.fa ? "یافته" : "findings"}`, `${n(item.analyzed)} ${state.fa ? "فایل" : "files"}`, date].filter(Boolean).join(" · ");
    card.append(top, meta);
    grid.append(card);
  }
  list.append(grid);
  renderTrend();
}

async function refreshHistory() {
  if (!(api && api.core && api.core.invoke)) return;
  try {
    const history = await api.core.invoke("scan_history");
    state.history = Array.isArray(history) ? history : [];
  } catch {
    state.history = [];
  }
  renderRecent();
}

function clearResult() {
  state.shareResult = null;
  state.result = null;
  state.error = "";
  state.notice = "";
  state.progress = null;
  state.canceling = false;
}

for (const id of ["profile", "scan-mode", "include-patterns", "memory-mb", "threads"]) {
  $(id).onchange = () => {
    if (state.targetPath && !state.busy && !state.inspecting) selectPath(state.targetPath);
    else render();
  };
}
$("include-patterns").oninput = () => render();
async function selectPath(path) {
  if (state.busy) return;
  if (state.inspecting) {
    state.reselect = true;
    return;
  }
  const value = typeof path === "string" ? path : "";
  const seq = ++state.inspectSeq;
  clearResult();
  state.targetPath = "";
  state.preview = null;
  if (!value) {
    state.error = "path";
    render();
    return;
  }
  state.targetPath = value;
  if (state.sharing) {
    render();
    return;
  }
  state.inspecting = true;
  render();
  try {
    const extra = scanArgs();
    const preview = await api.core.invoke("inspect_target", {
      path: value,
      profile: $("profile").value,
      mode: extra.mode,
      include: extra.include,
      languages: extra.languages,
    });
    if (seq !== state.inspectSeq) return;
    state.preview = preview;
    state.inspecting = false;
    state.error = "";
  } catch (e) {
    if (seq !== state.inspectSeq) return;
    state.inspecting = false;
    state.targetPath = "";
    state.preview = null;
    state.error = knownError(String(e));
  }
  render();
  if (state.reselect && state.targetPath && !state.busy) {
    state.reselect = false;
    selectPath(state.targetPath);
  }
}

function handleDrop(paths) {
  if (state.busy || state.inspecting) return;
  $("dropzone").classList.remove("over");
  if (!Array.isArray(paths) || paths.length !== 1) {
    clearResult();
    state.targetPath = "";
    state.preview = null;
    state.error = "multiple";
    render();
    return;
  }
  selectPath(paths[0]);
}

$("choose-folder").onclick = async () => {
  if (state.busy || state.inspecting) return;
  try {
    const path = await api.core.invoke("choose_folder");
    if (path) await selectPath(path);
  } catch {
    clearResult();
    state.error = "folder";
    render();
  }
};

$("choose-archive").onclick = async () => {
  if (state.busy || state.inspecting) return;
  try {
    const path = await api.core.invoke("choose_archive");
    if (path) await selectPath(path);
  } catch {
    clearResult();
    state.error = "archive-invalid";
    render();
  }
};

$("pair").onchange = () => {
  if (!$("pair").checked) state.baseline = "";
  render();
};
async function pickBaseline(command) {
  if (state.busy || state.inspecting) return;
  try {
    const path = await api.core.invoke(command);
    if (path) state.baseline = path;
  } catch {
    state.error = "path";
  }
  render();
}
$("prevFolder").onclick = () => pickBaseline("choose_folder");
$("prevArchive").onclick = () => pickBaseline("choose_archive");
$("erasePaths").onclick = async () => {
  if (!window.confirm(state.fa ? "سابقهٔ مسیرها و امتیازها پاک شود؟" : "Clear saved paths and scores?")) return;
  try {
    await api.core.invoke("clear_history");
    await refreshHistory();
  } catch {
    state.error = "save";
    render();
  }
};
$("go").onclick = async () => {
  if ($("go").disabled) return;
  if (state.busy || state.inspecting || !state.targetPath) return;
  clearResult();
  state.busy = true;
  state.canceling = false;
  state.progress = { phase: "validating", current: 0, total: null };
  render();
  try {
    const extra = scanArgs();
    if (state.sharing) {
      const data = await api.core.invoke("check_share", {path:state.targetPath, profile:$("profile").value});
      if (!["green","yellow","red"].includes(data?.report?.light)) throw "scan";
      state.shareResult = data;
      return;
    }
    const result = await api.core.invoke("analyze_target", {
      baseline: $("pair").checked ? state.baseline : null,
      remember: $("savePaths").checked,
      path: state.targetPath,
      profile: $("profile").value,
      fa: state.fa,
      mode: extra.mode,
      include: extra.include,
      languages: extra.languages,
      memoryMb: extra.memoryMb,
      threads: extra.threads,
    });
    state.result = result;
    if (!result.opened) state.notice = "browser";
    await refreshHistory();
  } catch (e) {
    state.error = knownError(String(e));
  } finally {
    state.busy = false;
    state.canceling = false;
    render();
    if (state.shareResult) $("shareResult").focus();
  }
};

$("cancel").onclick = async () => {
  if (!state.busy || state.canceling) return;
  state.canceling = true;
  render();
  try {
    await api.core.invoke("cancel_scan");
  } catch {
    state.canceling = false;
    render();
  }
};

$("again").onclick = async () => {
  try {
    await api.core.invoke("reopen");
    state.notice = "";
  } catch {
    state.notice = "browser";
  }
  render();
};

for (const code of ["fa", "en"]) {
  $(code).onclick = () => {
    if (state.busy) return;
    state.fa = code === "fa";
    try {
      localStorage.setItem("language", code);
    } catch {}
    render();
  };
}

$("theme").onclick = () => {
  if (state.busy) return;
  state.theme = state.theme === "dark" ? "light" : "dark";
  try {
    localStorage.setItem("theme", state.theme);
  } catch {}
  render();
};

if (api && api.event && api.event.listen) {
  api.event
    .listen("scan-progress", (event) => {
      if (!state.busy) return;
      state.progress = event.payload || state.progress;
      renderProgress();
    })
    .catch(() => {});
}

if (api && api.webview && api.webview.getCurrentWebview) {
  try {
    api.webview.getCurrentWebview().onDragDropEvent(({ payload }) => {
      const zone = $("dropzone");
      if (!payload) return;
      if (payload.type === "enter" || payload.type === "over") {
        zone.classList.toggle("over", !state.busy && !state.inspecting);
      } else if (payload.type === "leave") {
        zone.classList.remove("over");
      } else if (payload.type === "drop") {
        zone.classList.remove("over");
        handleDrop(payload.paths || []);
      }
    });
  } catch {}
}

render();
refreshHistory();
