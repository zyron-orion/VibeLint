// Dashboard additions that do not depend on the main renderer closure:
// theme toggle, export controls, scope panel, comparison panel, language share,
// referenced file tree, local report history/health trend and selection tools.
(() => {
  "use strict";
  const dataEl = document.getElementById("report-data");
  if (!dataEl) return;
  let data;
  try {
    data = JSON.parse(dataEl.textContent);
  } catch {
    return;
  }
  const findings = Array.isArray(data.findings) ? data.findings : [];
  const projects = Array.isArray(data.projects) ? data.projects : [];
  const scope = data.scope || null;
  const comparison = data.comparison || null;
  const snippets = data.snippets || {};
  const HEALTH_KEY = "vibelint.theme";
  const HISTORY_KEY = "vibelint.reportHistory.v1";


  const t = (en, fa) => (isFa() ? fa : en);
  const ico3d = (kind, size, fallbackPath) => (typeof window.vlIcon3d === "function" ? window.vlIcon3d(kind, size || 30) : svg(fallbackPath, 19));
  const num = (n) => Number(n || 0).toLocaleString(isFa() ? "fa-IR" : "en");
  const fmt = (n, d) => Number(n || 0).toLocaleString(isFa() ? "fa-IR" : "en", { maximumFractionDigits: d == null ? 1 : d });



  function svg(path, size) {
    const s = document.createElementNS("http://www.w3.org/2000/svg", "svg");
    s.setAttribute("viewBox", "0 0 24 24");
    s.setAttribute("aria-hidden", "true");
    if (size) {
      s.setAttribute("width", size);
      s.setAttribute("height", size);
    }
    const p = document.createElementNS(s.namespaceURI, "path");
    p.setAttribute("d", path);
    s.append(p);
    return s;
  }
  function storageGet(k) {
    try {
      return localStorage.getItem(k);
    } catch {
      return null;
    }
  }

  function langName(k) {
    const map = {
      typescript: "TypeScript", javascript: "JavaScript", jsx: "JSX", tsx: "TSX", vue: "Vue",
      svelte: "Svelte", html: "HTML", css: "CSS", scss: "SCSS", sql: "SQL", json: "JSON",
      yaml: "YAML", toml: "TOML", xml: "XML", markdown: "Markdown", dockerfile: "Dockerfile",
      csharp: "C#", cpp: "C++", powershell: "PowerShell", shell: "Shell",
    };
    return map[k] || (k ? k.charAt(0).toUpperCase() + k.slice(1) : k);
  }

  // ---- theme ---------------------------------------------------------------
  function currentTheme() {
    return document.documentElement.dataset.theme === "dark" ? "dark" : "light";
  }
  function applyTheme(theme) {
    if (theme === "dark") document.documentElement.dataset.theme = "dark";
    else delete document.documentElement.dataset.theme;
    document.documentElement.style.colorScheme = theme === "dark" ? "dark" : "light";
  }
  function themeButton() {
    const b = btn("action themeToggle", () => {
      const next = currentTheme() === "dark" ? "light" : "dark";
      applyTheme(next);
      storageSet(HEALTH_KEY, next);
      updateThemeButton(b);
    });
    b.setAttribute("aria-label", t("Toggle dark mode", "تغییر حالت تاریک"));
    b.title = t("Toggle dark mode", "تغییر حالت تاریک");
    b.setAttribute("aria-pressed", String(currentTheme() === "dark"));
    updateThemeButton(b);
    return b;
  }
  function updateThemeButton(b) {
    const dark = currentTheme() === "dark";
    b.replaceChildren(
      ico3d(dark ? "sun" : "moon", 20, dark ? "M12 4v2m0 12v2M4 12h2m12 0h2M6.3 6.3l1.4 1.4m8.6 8.6 1.4 1.4m0-11.4-1.4 1.4M7.7 16.3l-1.4 1.4M16 12a4 4 0 1 1-8 0 4 4 0 0 1 8 0" : "M20 14.5A8 8 0 0 1 9.5 4 8 8 0 1 0 20 14.5z"),
      el("span", "", dark ? t("Light", "روشن") : t("Dark", "تاریک")),
    );
    b.setAttribute("aria-pressed", String(dark));
  }

  // ---- export --------------------------------------------------------------
  function downloadText(name, text, type) {
    const blob = new Blob([text], { type });
    const a = document.createElement("a");
    a.href = URL.createObjectURL(blob);
    a.download = name;
    document.body.append(a);
    a.click();
    a.remove();
    setTimeout(() => URL.revokeObjectURL(a.href), 1500);
  }
  function summaryMarkdown() {
    const h = data.health;
    const s = data.summary || {};
    const c = data.coverage || {};
    const lines = [];
    lines.push("# VibeLint summary report", "");
    lines.push(`- Tool: VibeLint ${data.tool_version}`);
    lines.push(`- Mode: ${data.mode}`);
    if (data.base_revision) lines.push(`- Base: ${data.base_revision}`);
    lines.push(`- Health: ${h && h.score != null ? `${h.score}/100 (${h.grade || "n/a"}, ${h.status || ""})` : "not scored"}`);
    lines.push(`- Findings: ${s.visible ?? findings.length} visible of ${s.total ?? findings.length} total`);
    lines.push(`- Coverage: ${c.analyzed ?? 0} analyzed, ${c.failed ?? 0} failed, ${c.excluded ?? 0} excluded`, "");
    if (projects.length) {
      lines.push("## Projects", "");
      for (const p of projects.slice(0, 40)) {
        lines.push(`- ${p.name || p.root || "."}: ${p.health && p.health.score != null ? p.health.score + "/100" : "not scored"}, ${p.files} file(s), ${p.findings} finding(s)`);
      }
      lines.push("");
    }
    if (comparison) {
      lines.push("## Snapshot comparison", "");
      lines.push(`- Health: ${comparison.base.health_score ?? "n/a"} -> ${comparison.current.health_score ?? "n/a"}`);
      lines.push(`- Findings: ${comparison.base.total_findings} -> ${comparison.current.total_findings} (${comparison.new_findings} new, ${comparison.fixed_findings} fixed, ${comparison.remaining_findings} remaining)`);
      lines.push(`- Files: +${comparison.added_files} -${comparison.removed_files} ~${comparison.changed_files}`);
      lines.push(`- ${comparison.impact}`, "");
    }
    if (scope && scope.groups && scope.groups.length) {
      lines.push("## Analysis scope", "");
      lines.push(`Mode: ${scope.mode}; excluded ${scope.excluded_files} file(s).`);
      for (const g of scope.groups) lines.push(`- ${g.label}: ${g.files}`);
      lines.push("");
    }
    lines.push("## Findings", "");
    if (!findings.length) lines.push("No findings in this report.");
    for (const f of findings.slice(0, 200)) {
      lines.push(`- [${f.severity}] ${f.rule_id} at \`${f.location.path}:${f.location.line}:${f.location.column}\`: ${f.message}`);
    }
    if (findings.length > 200) lines.push(`- ... ${findings.length - 200} more finding(s) are in the full JSON report.`);
    lines.push("");
    return lines.join("\n");
  }

  // ---- panels --------------------------------------------------------------
  function comparisonPanel() {
    if (!comparison) return null;
    const panel = el("section", "panel comparePanel");
    panel.id = "comparison";
    const head = el("div", "heading", el("h2", "", ico3d("compare", 30, "M4 7h11m0 0-3-3m3 3-3 3M20 17H9m0 0 3-3m-3 3 3 3"), t("Snapshot comparison", "مقایسه دو نسخه")));
    panel.append(head);
    const caption = el("p", "muted panelNote", t(
      `Without Git: ${comparison.base_label} -> ${comparison.current_label}`,
      `بدون نیاز به Git: ${comparison.base_label} ← ${comparison.current_label}`,
    ));
    panel.append(caption);
    const b = comparison.base, c = comparison.current;
    const delta = (x, y) => {
      const d = Number(y) - Number(x);
      return (d > 0 ? "+" : "") + num(d);
    };
    const table = el("table", "compareTable");
    const rows = [
      [t("Health score", "امتیاز سلامت"), b.health_score ?? "n/a", c.health_score ?? "n/a", comparison.health_delta == null ? "n/a" : (comparison.health_delta > 0 ? "+" : "") + num(comparison.health_delta)],
      [t("Total findings", "کل مشکلات"), num(b.total_findings), num(c.total_findings), delta(b.total_findings, c.total_findings)],
      [t("Duplicates", "کدهای تکراری"), num(b.duplicates), num(c.duplicates), delta(b.duplicates, c.duplicates)],
      [t("Complex functions", "توابع پیچیده"), num(b.complexity), num(c.complexity), delta(b.complexity, c.complexity)],
      [t("Dead code", "کد مرده"), num(b.dead), num(c.dead), delta(b.dead, c.dead)],
      [t("Dependencies", "وابستگی‌ها"), num(b.deps), num(c.deps), delta(b.deps, c.deps)],
      [t("Analyzed files", "فایل‌های تحلیل‌شده"), num(b.analyzed), num(c.analyzed), delta(b.analyzed, c.analyzed)],
    ];
    const thead = el("thead", "", el("tr", "", el("th", "", t("Metric", "معیار")), el("th", "", t("Before", "قبل")), el("th", "", t("After", "بعد")), el("th", "", t("Change", "تغییر"))));
    const tbody = el("tbody");
    for (const [name, before, after, change] of rows) {
      tbody.append(el("tr", "", el("td", "", name), el("td", "num", String(before)), el("td", "num", String(after)), el("td", "num", String(change))));
    }
    table.append(thead, tbody);
    panel.append(el("div", "tableScroll", table));
    const counts = el("div", "compareCounts",
      el("span", "pill introduced", `${num(comparison.new_findings)} ${t("new", "جدید")}`),
      el("span", "pill resolved", `${num(comparison.fixed_findings)} ${t("fixed", "برطرف‌شده")}`),
      el("span", "pill existing", `${num(comparison.remaining_findings)} ${t("remaining", "باقی‌مانده")}`),
      el("span", "pill low", `${num(comparison.added_files)} ${t("added files", "فایل افزوده")}`),
      el("span", "pill low", `${num(comparison.removed_files)} ${t("removed files", "فایل حذف‌شده")}`),
      el("span", "pill low", `${num(comparison.changed_files)} ${t("changed files", "فایل تغییرکرده")}`),
    );
    panel.append(counts);
    panel.append(el("p", "compareImpact", comparison.impact));
    const findPath = (p) => {
      const q = document.getElementById("q");
      if (!q) return;
      q.value = p;
      q.dispatchEvent(new Event("input", { bubbles: true }));
      document.getElementById("findings")?.scrollIntoView({ block: "start" });
    };
    const listBlock = (title, paths, kind) => {
      if (!paths || !paths.length) return null;
      const det = el("details", "comparePaths");
      det.append(el("summary", "", `${title} (${num(paths.length)})`));
      for (const p of paths.slice(0, 100)) {
        det.append(btn("pathLink " + kind, () => findPath(p), p));
      }
      if (paths.length > 100) det.append(el("p", "muted", t(`Showing first 100 of ${paths.length} paths.`, `نمایش ۱۰۰ مسیر نخست از ${paths.length} مسیر.`)));
      return det;
    };
    panel.append(
      listBlock(t("Changed files", "فایل‌های تغییرکرده"), comparison.changed_paths, "changed") || el("span"),
      listBlock(t("Added files", "فایل‌های اضافه‌شده"), comparison.added_paths, "added") || el("span"),
      listBlock(t("Removed files", "فایل‌های حذف‌شده"), comparison.removed_paths, "removed") || el("span"),
    );
    if (comparison.paths_truncated) panel.append(el("p", "muted", t("Path lists are truncated at 1000 entries in JSON.", "فهرست مسیرها در JSON تا ۱۰۰۰ مورد کوتاه شده است.")));
    return panel;
  }

  function languagePanel() {
    const langs = Object.entries((data.coverage && data.coverage.languages) || {}).sort((a, b) => b[1] - a[1]);
    if (!langs.length) return null;
    const total = langs.reduce((sum, [, n]) => sum + Number(n || 0), 0) || 1;
    const panel = el("section", "panel langPanel");
    panel.id = "languages";
    panel.append(el("div", "heading", el("h2", "", ico3d("languages", 30, "M4 5h16M4 12h10M4 19h7"), t("Language share", "سهم زبان‌ها"))));
    panel.append(el("p", "muted panelNote", t("Share of analyzed files by language from this report.", "سهم فایل‌های تحلیل‌شده به تفکیک زبان در همین گزارش.")));
    const bar = el("div", "langBar");
    bar.setAttribute("role", "img");
    bar.setAttribute("aria-label", langs.map(([l, n]) => `${langName(l)} ${num(n)}`).join(", "));
    const legend = el("div", "langLegend");
    const langColors = {
      rust: "#ff6b35",
      markdown: "#14b8a6",
      javascript: "#facc15",
      typescript: "#3b82f6",
      json: "#a78bfa",
      jsonc: "#d946ef",
      python: "#fb7185",
      yaml: "#38bdf8",
      css: "#84cc16",
      scss: "#c084fc",
      shell: "#f97316",
      bash: "#fb923c",
      html: "#22d3ee",
      powershell: "#6366f1",
      toml: "#94a3b8",
      go: "#06b6d4",
      java: "#f59e0b",
      c: "#60a5fa",
      cpp: "#818cf8",
      sql: "#e879f9",
      xml: "#4ade80",
      svg: "#2dd4bf",
    };
    const palette = [
      "#ff6b35", "#14b8a6", "#facc15", "#a78bfa", "#fb7185",
      "#38bdf8", "#84cc16", "#f43f5e", "#22d3ee", "#d946ef",
      "#6366f1", "#4ade80", "#fb923c", "#60a5fa", "#eab308",
      "#2dd4bf",
    ];
    const usedColors = new Set();
    const pickLangColor = (lang, idx) => {
      const key = String(lang || "").toLowerCase();
      const preferred = langColors[key];
      if (preferred && !usedColors.has(preferred)) {
        usedColors.add(preferred);
        return preferred;
      }
      for (let k = 0; k < palette.length; k++) {
        const c = palette[(idx + k) % palette.length];
        if (!usedColors.has(c)) {
          usedColors.add(c);
          return c;
        }
      }
      const hue = (idx * 137.508) % 360;
      return `hsl(${Math.round(hue)} 78% 60%)`;
    };
    let lang3dSeq = 0;
    const shadeHex = (hex, amt) => {
      const m = /^#?([0-9a-f]{6})$/i.exec(String(hex || "").trim());
      if (!m) return "#555555";
      const n = parseInt(m[1], 16);
      const clamp = (v) => Math.max(0, Math.min(255, Math.round(v)));
      const r = clamp(((n >> 16) & 255) + amt);
      const g = clamp(((n >> 8) & 255) + amt);
      const b = clamp((n & 255) + amt);
      return "#" + ((1 << 24) + (r << 16) + (g << 8) + b).toString(16).slice(1);
    };
    const lang3dPalettes = {
      rust:       ["#ffb07a", "#f26322", "#a83307", "#4d1603", "#ffffff"],
      markdown:   ["#5eead4", "#0d9488", "#0f5e56", "#052e2b", "#ffffff"],
      javascript: ["#fef08a", "#facc15", "#ca8a04", "#713f12", "#2b1d05"],
      typescript: ["#93c5fd", "#2563eb", "#1e40af", "#0f2057", "#ffffff"],
      python:     ["#fda4af", "#e11d48", "#9f1239", "#4c0519", "#ffffff"],
      json:       ["#c4b5fd", "#7c3aed", "#5b21b6", "#2e1065", "#ffffff"],
      jsonc:      ["#f0abfc", "#c026d3", "#86198f", "#4a044e", "#ffffff"],
      yaml:       ["#7dd3fc", "#0284c7", "#075985", "#082f49", "#ffffff"],
      css:        ["#bef264", "#65a30d", "#3f6212", "#1a2e05", "#1c2606"],
      scss:       ["#f9a8d4", "#db2777", "#9d174d", "#500724", "#ffffff"],
      shell:      ["#fdba74", "#ea580c", "#9a3412", "#431407", "#ffffff"],
      bash:       ["#fdba74", "#ea580c", "#9a3412", "#431407", "#ffffff"],
      html:       ["#67e8f9", "#0891b2", "#155e75", "#083344", "#ffffff"],
      powershell: ["#a5b4fc", "#4f46e5", "#3730a3", "#1e1b4b", "#ffffff"],
      toml:       ["#cbd5e1", "#64748b", "#334155", "#0f172a", "#ffffff"],
      go:         ["#67e8f9", "#06b6d4", "#0e7490", "#083344", "#ffffff"],
      sql:        ["#e879f9", "#a21caf", "#701a75", "#3b0764", "#ffffff"],
      java:       ["#fde68a", "#d97706", "#92400e", "#451a03", "#ffffff"],
      c:          ["#93c5fd", "#3b82f6", "#1d4ed8", "#172554", "#ffffff"],
      cpp:        ["#a5b4fc", "#6366f1", "#4338ca", "#1e1b4b", "#ffffff"],
      xml:        ["#86efac", "#16a34a", "#166534", "#052e16", "#ffffff"],
      svg:        ["#5eead4", "#14b8a6", "#0f766e", "#042f2e", "#ffffff"],
    };
    const langTextGlyphs = {
      javascript: ["JS", 19.5, 29.2, -0.8],
      js: ["JS", 19.5, 29.2, -0.8],
      typescript: ["TS", 19.5, 29.2, -0.8],
      ts: ["TS", 19.5, 29.2, -0.8],
      json: ["{ }", 18.5, 28, -2.2],
      jsonc: ["{/}", 15.5, 27.4, -0.8],
      css: ["CSS", 14.8, 27.8, -0.6],
      scss: ["SC", 17.5, 27.8, -0.6],
      html: ["</>", 15.5, 27.6, -0.8],
      xml: ["XML", 14.5, 27.6, -0.8],
      svg: ["SVG", 14.5, 27.6, -0.8],
      shell: ["$_", 18.5, 28.4, -0.5],
      bash: ["$_", 18.5, 28.4, -0.5],
      sh: ["$_", 18.5, 28.4, -0.5],
      powershell: ["PS>", 14.6, 27.8, -0.6],
      ps1: ["PS>", 14.6, 27.8, -0.6],
      toml: ["[ ]", 18.5, 28, -2],
      go: ["GO", 18.5, 28.6, -0.5],
      sql: ["SQL", 14.4, 27.8, -0.6],
      java: ["JV", 18.5, 28.6, -0.5],
      c: ["C", 21, 29.2, 0],
      cpp: ["C+", 17.5, 28.6, -0.5],
      "c++": ["C+", 17.5, 28.6, -0.5],
    };
    const langVectorGlyphs = {
      rust: (addPaths, addTxt, mid) => {
        addPaths([
          { tag: "path", attrs: { d: "M24 9l2 3.1a9.8 9.8 0 0 1 3.4 1.4l3.5-.9 1.8 3.2-2.4 2.7a9.8 9.8 0 0 1 0 3.8l2.4 2.7-1.8 3.2-3.5-.9a9.8 9.8 0 0 1-3.4 1.4L24 31.8l-2-3.1a9.8 9.8 0 0 1-3.4-1.4l-3.5.9-1.8-3.2 2.4-2.7a9.8 9.8 0 0 1 0-3.8l-2.4-2.7 1.8-3.2 3.5.9A9.8 9.8 0 0 1 22 12.1z", fill: "none", "stroke-width": "2.1", "stroke-linejoin": "round" } },
          { tag: "circle", attrs: { cx: "24", cy: "20.4", r: "6.4", fill: mid, stroke: "none", opacity: "0.95" } },
        ]);
        addTxt("R", 12.8, 25, 0);
      },
      markdown: (addPaths) => addPaths([
        { tag: "rect", attrs: { x: "9.5", y: "12.8", width: "29", height: "17.4", rx: "3.4", fill: "none", "stroke-width": "2.2" } },
        { tag: "path", attrs: { d: "M14.2 25.5v-8l3.7 4.4 3.7-4.4v8M31 17.5v6.4m-2.8-2.6 2.8 3 2.8-3", fill: "none", "stroke-width": "2.2", "stroke-linecap": "round", "stroke-linejoin": "round" } },
      ]),
      python: (addPaths, _addTxt, mid) => addPaths([
        { tag: "path", attrs: { d: "M23.7 10c-4.7 0-4.4 2-4.4 2v3h5.6v1.2h-8.2s-3.9-.4-3.9 4.7 3.4 4.9 3.4 4.9h2.1v-2.4s-.1-3.4 3.4-3.4h5.7s3.2-.05 3.2-3.1v-3.7s.5-3.2-6.9-3.2z", stroke: "none" } },
        { tag: "path", attrs: { d: "M24.3 32.8c4.7 0 4.4-2 4.4-2v-3h-5.6v-1.2h8.2s3.9.4 3.9-4.7-3.4-4.9-3.4-4.9h-2.1v2.4s.1 3.4-3.4 3.4h-5.7s-3.2.05-3.2 3.1v3.7s-.5 3.2 6.9 3.2z", stroke: "none", "fill-opacity": "0.86" } },
        { tag: "circle", attrs: { cx: "21.3", cy: "12.9", r: "1.1", fill: mid, stroke: "none" } },
        { tag: "circle", attrs: { cx: "26.7", cy: "29.9", r: "1.1", fill: mid, stroke: "none" } },
      ]),
      yaml: (addPaths) => addPaths([
        { tag: "rect", attrs: { x: "11.5", y: "13", width: "8", height: "3.2", rx: "1.6", stroke: "none" } },
        { tag: "rect", attrs: { x: "22", y: "13", width: "14.5", height: "3.2", rx: "1.6", stroke: "none", "fill-opacity": "0.75" } },
        { tag: "rect", attrs: { x: "16", y: "19.8", width: "7", height: "3.2", rx: "1.6", stroke: "none" } },
        { tag: "rect", attrs: { x: "25.5", y: "19.8", width: "11", height: "3.2", rx: "1.6", stroke: "none", "fill-opacity": "0.75" } },
        { tag: "rect", attrs: { x: "11.5", y: "26.6", width: "12", height: "3.2", rx: "1.6", stroke: "none" } },
        { tag: "rect", attrs: { x: "26", y: "26.6", width: "10.5", height: "3.2", rx: "1.6", stroke: "none", "fill-opacity": "0.75" } },
      ]),
    };
    langVectorGlyphs.md = langVectorGlyphs.markdown;
    langVectorGlyphs.py = langVectorGlyphs.python;
    langVectorGlyphs.yml = langVectorGlyphs.yaml;

    const resolveLangPalette = (key, baseColor) => {
      const pal = lang3dPalettes[key];
      if (pal) return pal;
      const isHex = /^#/.test(baseColor);
      return [
        isHex ? shadeHex(baseColor, 44) : baseColor,
        baseColor,
        isHex ? shadeHex(baseColor, -48) : "#2c231c",
        isHex ? shadeHex(baseColor, -90) : "#17120e",
        "#ffffff",
      ];
    };

    const makeLangDefs = (mk, uid, top, mid, bot, deep, isDarkFg) => {
      const defs = mk("defs");
      const bg = mk("linearGradient", { id: uid + "_b", x1: "10%", y1: "0%", x2: "90%", y2: "100%" });
      bg.append(mk("stop", { offset: "0%", "stop-color": top }), mk("stop", { offset: "46%", "stop-color": mid }), mk("stop", { offset: "100%", "stop-color": bot }));
      const aura = mk("radialGradient", { id: uid + "_a", cx: "32%", cy: "22%", r: "65%" });
      aura.append(mk("stop", { offset: "0%", "stop-color": "#ffffff", "stop-opacity": "0.34" }), mk("stop", { offset: "100%", "stop-color": "#ffffff", "stop-opacity": "0" }));
      const gloss = mk("linearGradient", { id: uid + "_g", x1: "0%", y1: "0%", x2: "0%", y2: "100%" });
      gloss.append(mk("stop", { offset: "0%", "stop-color": "#ffffff", "stop-opacity": isDarkFg ? "0.55" : "0.42" }), mk("stop", { offset: "100%", "stop-color": "#ffffff", "stop-opacity": "0" }));
      const slab = mk("linearGradient", { id: uid + "_d", x1: "0%", y1: "0%", x2: "100%", y2: "100%" });
      slab.append(mk("stop", { offset: "0%", "stop-color": bot }), mk("stop", { offset: "100%", "stop-color": deep }));
      const clip = mk("clipPath", { id: uid + "_c" });
      clip.append(mk("rect", { x: "3", y: "2.5", width: "42", height: "38.5", rx: "12.5" }));
      defs.append(bg, aura, gloss, slab, clip);
      return defs;
    };

    const langLogo3d = (lang, baseColor, size = 34) => {
      const ns = "http://www.w3.org/2000/svg";
      const mk = makeSvgNode;
      const key = String(lang || "").toLowerCase();
      const uid = "vllang3d_" + (++lang3dSeq);
      const [top, mid, bot, deep, fgColor] = resolveLangPalette(key, baseColor);
      const isDarkFg = fgColor !== "#ffffff";
      const s = mk("svg", { viewBox: "0 0 48 48", width: size, height: size, class: "icon3d langLogo3d", "aria-hidden": "true", stroke: "none" });
      s.append(
        makeLangDefs(mk, uid, top, mid, bot, deep, isDarkFg),
        mk("ellipse", { cx: "24", cy: "44.2", rx: "15.5", ry: "2.4", fill: deep, opacity: "0.24", stroke: "none" }),
        mk("rect", { x: "3", y: "6.5", width: "42", height: "38", rx: "12.5", fill: `url(#${uid}_d)`, stroke: "none" }),
        mk("rect", { x: "3", y: "2.5", width: "42", height: "38.5", rx: "12.5", fill: `url(#${uid}_b)`, stroke: "none" }),
        mk("rect", { x: "3", y: "2.5", width: "42", height: "38.5", rx: "12.5", fill: `url(#${uid}_a)`, stroke: "none" }),
        mk("path", { d: "M12 3.8h24a9 9 0 0 1 8.5 6.2c-5.4 4.8-13 7.8-20.5 7.8S8.9 14.8 3.5 10A9 9 0 0 1 12 3.8z", fill: `url(#${uid}_g)`, "clip-path": `url(#${uid}_c)`, stroke: "none" }),
        mk("rect", { x: "3.8", y: "3.3", width: "40.4", height: "36.9", rx: "11.7", fill: "none", stroke: "#ffffff", "stroke-opacity": isDarkFg ? "0.52" : "0.34", "stroke-width": "1.1" }),
      );
      const shColor = isDarkFg ? "rgba(255,255,255,0.48)" : deep;
      const shOp = isDarkFg ? "0.52" : "0.34";
      const addTxt = (str, fs, yPos = 27.6, ls = -0.6) => {
        const base = { x: "24", "text-anchor": "middle", stroke: "none", "font-size": String(fs), "font-weight": "900", "font-family": "ui-monospace,SFMono-Regular,Consolas,system-ui,sans-serif", "letter-spacing": String(ls) };
        const sh = mk("text", { ...base, y: String(yPos + 1.2), fill: shColor, opacity: shOp });
        sh.textContent = str;
        const fg = mk("text", { ...base, y: String(yPos), fill: fgColor });
        fg.textContent = str;
        s.append(sh, fg);
      };
      const addPaths = (items) => {
        const sh = mk("g", { transform: "translate(0 1.3)", opacity: shOp, fill: shColor, stroke: shColor });
        const fg = mk("g", { fill: fgColor, stroke: fgColor });
        for (const it of items) { sh.append(mk(it.tag, it.attrs)); fg.append(mk(it.tag, it.attrs)); }
        s.append(sh, fg);
      };
      const drawVec = langVectorGlyphs[key];
      if (drawVec) {
        drawVec(addPaths, addTxt, mid);
      } else {
        const spec = langTextGlyphs[key] || [key.slice(0, 2).toUpperCase() || "<>", 18, 28.2, -0.4];
        addTxt(...spec);
      }
      return s;
    };

    langs.forEach(([lang, count], i) => {
      const pct = (Number(count) / total) * 100;
      const pal = lang3dPalettes[String(lang || "").toLowerCase()];
      const color = pal ? pal[1] : pickLangColor(lang, i);
      const seg = el("span", "langSeg");
      seg.style.width = pct + "%";
      seg.style.background = color;
      seg.title = `${langName(lang)} ${num(count)} (${fmt(pct, 1)}%)`;
      bar.append(seg);
      const row = btn("langRow", () => {
        const sel = document.getElementById("language");
        if (sel) {
          sel.value = lang;
          sel.dispatchEvent(new Event("change", { bubbles: true }));
          document.getElementById("findings")?.scrollIntoView({ block: "start" });
        }
      }, langLogo3d(lang, color, 34), el("span", "langName", langName(lang)), el("span", "langCount", num(count)), el("span", "langPct", fmt(pct, 1) + "%"));
      row.style.setProperty("--lc", color);
      legend.append(row);
    });
    panel.append(bar, legend);
    return panel;
  }

  function scopePanel() {
    if (!scope) return null;
    const panel = el("section", "panel scopePanel");
    panel.id = "scope";
    panel.append(el("div", "heading", el("h2", "", ico3d("scope", 30, "M4 6h16v12H4zM8 6V4h8v2M4 11h16"), t("Analysis scope", "محدودهٔ تحلیل"))));
    const modeLabel = { smart: t("Smart (recommended)", "هوشمند (پیشنهادی)"), full: t("Full", "کامل"), custom: t("Custom", "سفارشی") }[scope.mode] || scope.mode;
    panel.append(el("p", "panelNote", t(
      `Mode: ${modeLabel}. ${num(scope.included_files)} file(s) selected; ${num(scope.excluded_files)} excluded by scope policy. Scope exclusions stay visible and do not lower coverage as failures.`,
      `حالت: ${modeLabel}. ${num(scope.included_files)} فایل انتخاب و ${num(scope.excluded_files)} فایل با سیاست محدوده کنار گذاشته شد. این موارد قابل مشاهده‌اند و به‌عنوان خطای پوشش حساب نمی‌شوند.`,
    )));
    if (scope.groups && scope.groups.length) {
      const grid = el("div", "scopeGroups");
      for (const g of scope.groups) {
        grid.append(el("div", "scopeGroup", el("b", "", num(g.files)), el("span", "", t(groupLabelEn(g.class) || g.label, groupLabelFa(g.class) || g.label))));
      }
      panel.append(grid);
    } else {
      panel.append(el("p", "muted", t("No files were excluded by scope policy.", "هیچ فایلی با سیاست محدوده کنار گذاشته نشد.")));
    }
    if (scope.excluded && scope.excluded.length) {
      const det = el("details", "scopeExcluded");
      det.append(el("summary", "", t(`View excluded files (${num(scope.excluded.length)})`, `نمایش فایل‌های مستثنا (${num(scope.excluded.length)})`)));
      const input = el("input", "scopeFilterInput");
      input.type = "search";
      input.placeholder = t("Filter excluded paths…", "فیلتر مسیرهای مستثنا…");
      input.setAttribute("aria-label", t("Filter excluded paths", "فیلتر مسیرهای مستثنا"));
      const list = el("div", "scopeExcludedList");
      const commands = el("pre", "scopeCommand");
      commands.id = "scope-command";
      commands.dir = "ltr";
      const chosen = new Set();
      const refreshCmd = () => {
        const inc = [...chosen].map((p) => `--include '${p.replace(/'/g, "")}'`).join(" ");
        commands.textContent = `vibelint scan . --scan-mode smart${inc ? " " + inc : ""}`;
      };
      refreshCmd();
      const paint = () => {
        list.replaceChildren();
        const q = input.value.trim().toLowerCase();
        for (const item of scope.excluded) {
          if (q && !item.path.toLowerCase().includes(q)) continue;
          const box = el("input");
          box.type = "checkbox";
          box.checked = chosen.has(item.path);
          box.setAttribute("aria-label", t("Include in custom command: ", "افزودن به فرمان سفارشی: ") + item.path);
          box.onchange = () => {
            if (box.checked) chosen.add(item.path);
            else chosen.delete(item.path);
            refreshCmd();
          };
          list.append(el("label", "scopePathRow", box, el("code", "", item.path), el("span", "muted", item.reason || "")));
        }
        if (!list.childNodes.length) list.append(el("p", "muted", t("No excluded path matches this filter.", "هیچ مسیر مستثنایی با این فیلتر پیدا نشد.")));
      };
      input.oninput = paint;
      paint();
      const copyCmd = btn("action", async () => {
        try {
          await navigator.clipboard.writeText(commands.textContent);
          copyCmd.textContent = t("Copied command", "فرمان کپی شد");
          setTimeout(() => (copyCmd.textContent = t("Copy command with selected files", "کپی فرمان با فایل‌های انتخابی")), 1500);
        } catch {
          window.prompt(t("Copy this command", "این فرمان را کپی کنید"), commands.textContent);
        }
      }, t("Copy command with selected files", "کپی فرمان با فایل‌های انتخابی"));
      det.append(
        el("p", "muted", t("Select excluded files to build a CLI command that includes them. Reports are static; rerun the scan to change the score.", "فایل‌های مستثنا را انتخاب کنید تا فرمان CLI برای افزودن آن‌ها ساخته شود. گزارش ایستا است؛ برای تغییر امتیاز اسکن را دوباره اجرا کنید.")),
        input, list, commands, copyCmd,
      );
      if (scope.excluded_truncated) det.append(el("p", "muted", t("The excluded list is truncated in this report; the count above is complete.", "فهرست مستثناها در این گزارش کوتاه شده است؛ شمارش بالا کامل است.")));
      panel.append(det);
    }
    if (scope.mode === "smart") {
      const cmd = el("code", "scopeInlineCmd", "vibelint scan . --scan-mode full");
      cmd.dir = "ltr";
      const hint = el(
        "div",
        "scopeHintBar",
        el("span", "", t("To include everything in the next scan:", "برای تحلیل همهٔ فایل‌ها در اسکن بعدی:")),
        cmd,
      );
      panel.append(hint);
    }
    return panel;
  }
  function groupLabelEn(c) {
    return { tests: "Tests", fixtures: "Fixtures and test data", benchmarks: "Benchmarks", samples: "Samples and examples", third_party: "Third-party code", generated_report: "Generated HTML reports", custom_filter: "Outside custom include patterns", language_filter: "Excluded by language filter" }[c];
  }
  function groupLabelFa(c) {
    return { tests: "تست‌ها", fixtures: "فیکسچرها و داده‌های تست", benchmarks: "بنچمارک‌ها", samples: "نمونه‌ها و مثال‌ها", third_party: "کد شخص ثالث", generated_report: "گزارش‌های HTML تولیدشده", custom_filter: "خارج از الگوهای سفارشی", language_filter: "کنارگذاشته‌شده با فیلتر زبان" }[c];
  }

  // ---- file tree -----------------------------------------------------------
  function fileTreePanel() {
    const refs = new Map();
    const add = (p, kind) => {
      if (!p || typeof p !== "string") return;
      if (!refs.has(p)) refs.set(p, new Set());
      refs.get(p).add(kind);
    };
    for (const f of findings) {
      add(f.location && f.location.path, "finding");
      for (const r of f.related_locations || []) add(r.path, "related");
    }
    for (const p of Object.keys(snippets)) add(snippets[p].path, "snippet");
    for (const p of (data.coverage && data.coverage.unsupported) || []) add(p.path, "info");
    for (const p of projects) for (const m of p.manifests || []) add(m, "manifest");
    if (scope && scope.excluded) for (const e of scope.excluded) add(e.path, "excluded");
    if (!refs.size) return null;
    const allPaths = [...refs.keys()].sort();
    const MAX_TREE_PATHS = 1500;
    const paths = allPaths.slice(0, MAX_TREE_PATHS);
    const root = { dirs: new Map(), files: [] };
    for (const p of paths) {
      const parts = p.split("/");
      let node = root;
      for (let i = 0; i < parts.length - 1; i++) {
        if (!node.dirs.has(parts[i])) node.dirs.set(parts[i], { dirs: new Map(), files: [] });
        node = node.dirs.get(parts[i]);
      }
      node.files.push({ name: parts[parts.length - 1], path: p, kinds: refs.get(p) });
    }
    const query = document.getElementById("q");
    const focusPath = (p) => {
      if (!query) return;
      query.value = p;
      query.dispatchEvent(new Event("input", { bubbles: true }));
      document.getElementById("findings")?.scrollIntoView({ block: "start" });
    };
    function renderNode(node, name, depth) {
      const count = countFiles(node);
      const branch = depth === 0 ? el("div", "treeRoot") : el("details", "treeDir");
      if (depth > 0) {
        const sum = el("summary", "", el("span", "treeName", name), el("span", "treeCount", num(count)));
        branch.append(sum);
        if (depth <= 2) branch.open = true;
      }
      const kids = el("div", "treeChildren");
      for (const [dname, child] of [...node.dirs.entries()].sort((a, b) => a[0].localeCompare(b[0]))) {
        kids.append(renderNode(child, dname, depth + 1));
      }
      for (const f of node.files.sort((a, b) => a.name.localeCompare(b.name))) {
        const kinds = [...f.kinds].map((k) => t(k, { finding: "یافته", related: "مرتبط", snippet: "قطعه کد", info: "اطلاعات", manifest: "مانیفست", excluded: "مستثنا" }[k] || k)).join(" · ");
        const nameEl = el("span", "treeName", f.name);
        nameEl.dir = "ltr";
        const b = btn("treeFile", () => focusPath(f.path), svg("M6 3h8l4 4v14H6zM14 3v5h4", 15), nameEl, el("span", "treeKinds", kinds));
        b.title = f.path;
        kids.append(b);
      }
      branch.append(kids);
      return branch;
    }
    function countFiles(node) {
      let n = node.files.length;
      for (const child of node.dirs.values()) n += countFiles(child);
      return n;
    }
    const panel = el("section", "panel fileTreePanel");
    panel.id = "file-tree";
    panel.append(el("div", "heading", el("h2", "", ico3d("folder", 30, "M3 6h6l2 2h10v10H3z"), t("Referenced files", "درخت فایل‌ها"), el("span", "count", num(allPaths.length)))));
    panel.append(el("p", "muted panelNote", t(
      "Folders and files referenced by findings, snippets, manifests and coverage notes in this report. Click a file to filter findings by its path.",
      "پوشه‌ها و فایل‌های ارجاع‌شده در یافته‌ها، قطعه‌کدها، مانیفست‌ها و پیام‌های پوشش این گزارش. برای فیلتر یافته‌ها روی مسیر، روی فایل کلیک کنید.",
    )));
    if (allPaths.length > MAX_TREE_PATHS) {
      panel.append(el("p", "muted", t(
        `The tree shows the first ${num(MAX_TREE_PATHS)} of ${num(allPaths.length)} referenced paths to keep large reports responsive. Use the filter below to search all paths.`,
        `درخت برای روان ماندن گزارش‌های بزرگ ${num(MAX_TREE_PATHS)} مسیر نخست از ${num(allPaths.length)} مسیر را نشان می‌دهد. برای جست‌وجو در همهٔ مسیرها از فیلتر زیر استفاده کنید.`,
      )));
    }
    const filter = el("input", "treeFilter");
    filter.type = "search";
    filter.placeholder = t("Filter paths in this tree…", "فیلتر مسیرها در این درخت…");
    filter.setAttribute("aria-label", filter.placeholder);
    const tree = el("div", "treeWrap");
    const paint = () => {
      const q = filter.value.trim().toLowerCase();
      tree.replaceChildren();
      if (!q) {
        tree.append(renderNode(root, ".", 0));
        return;
      }
      for (const p of allPaths.filter((x) => x.toLowerCase().includes(q))) {
        const kinds = [...refs.get(p)].join(", ");
        const b = btn("treeFile", () => focusPath(p), svg("M6 3h8l4 4v14H6zM14 3v5h4", 15), el("span", "treeName", p), el("span", "treeKinds", kinds));
        tree.append(b);
      }
    };
    filter.oninput = paint;
    paint();
    panel.append(filter, tree);
    return panel;
  }

  // ---- report history and health trend ------------------------------------
  function reportFingerprint() {
    const h = data.health;
    return [data.mode, data.tool_version, data.base_revision || "", h && h.score != null ? h.score : "na", findings.length, (data.coverage && data.coverage.analyzed) || 0, findings[0] ? findings[0].id : ""].join("|");
  }
  function loadHistory() {
    try {
      const raw = JSON.parse(storageGet(HISTORY_KEY) || "[]");
      return Array.isArray(raw) ? raw.filter((x) => x && typeof x.key === "string").slice(-20) : [];
    } catch {
      return [];
    }
  }
  function saveHistory(list) {
    return storageSet(HISTORY_KEY, JSON.stringify(list.slice(-20)));
  }
  function recordHistory() {
    const list = loadHistory();
    const key = reportFingerprint();
    const scored = data.health && data.health.score != null ? data.health.score : null;
    const entry = {
      key,
      label: (projects[0] && (projects[0].name || projects[0].root)) || data.base_revision || t("Project scan", "اسکن پروژه"),
      mode: data.mode,
      score: scored,
      findings: findings.length,
      analyzed: (data.coverage && data.coverage.analyzed) || 0,
      at: new Date().toISOString(),
    };
    const idx = list.findIndex((x) => x.key === key);
    if (idx >= 0) {
      entry.at = list[idx].at || entry.at;
      list[idx] = entry;
    } else {
      list.push(entry);
    }
    const ok = saveHistory(list);
    return { list: list.slice(-20), ok };
  }
  function trendSvg(entries) {
    const points = entries.filter((e) => typeof e.score === "number");
    if (points.length < 2) return null;
    const w = 780, h = 232, padL = 56, padR = 44, padT = 40, padB = 42;
    const plotInset = 24;
    const ns = "http://www.w3.org/2000/svg";
    const mk = makeSvgNode;
    const s = mk("svg", {
      viewBox: `0 0 ${w} ${h}`,
      class: "trendChart",
      dir: "ltr",
      role: "img",
      "aria-label": t("Health score trend across saved reports", "روند امتیاز سلامت در گزارش‌های ذخیره‌شده"),
    });
    const defs = mk("defs");
    const areaGrad = mk("linearGradient", { id: "vl-trend-area", x1: "0", y1: "0", x2: "0", y2: "1" });
    areaGrad.append(
      mk("stop", { offset: "0%", "stop-color": "#ff7a33", "stop-opacity": "0.34" }),
      mk("stop", { offset: "55%", "stop-color": "#ff7a33", "stop-opacity": "0.10" }),
      mk("stop", { offset: "100%", "stop-color": "#ff7a33", "stop-opacity": "0.00" }),
    );
    const lineGrad = mk("linearGradient", { id: "vl-trend-line", x1: "0", y1: "0", x2: "1", y2: "0" });
    lineGrad.append(
      mk("stop", { offset: "0%", "stop-color": "#ffb067" }),
      mk("stop", { offset: "50%", "stop-color": "#ff7a33" }),
      mk("stop", { offset: "100%", "stop-color": "#ea580c" }),
    );
    const glow = mk("filter", { id: "vl-trend-glow", x: "-10%", y: "-30%", width: "120%", height: "160%" });
    glow.append(
      mk("feDropShadow", { dx: "0", dy: "4", stdDeviation: "4", "flood-color": "#ff7a33", "flood-opacity": "0.28" }),
    );
    defs.append(areaGrad, lineGrad, glow);
    s.append(defs);

    const max = 100;
    const min = 0;
    const innerL = padL + plotInset;
    const innerR = w - padR - plotInset;
    const x = (i) => innerL + (i * (innerR - innerL)) / (points.length - 1);
    const y = (v) => padT + ((max - v) * (h - padT - padB)) / (max - min || 1);

    // Subtle horizontal gridlines + clean Y-axis labels
    for (const tick of [0, 25, 50, 75, 100]) {
      const ty = y(tick);
      s.append(mk("line", {
        x1: padL, x2: w - padR, y1: ty.toFixed(1), y2: ty.toFixed(1),
        class: tick === 0 ? "trendGrid trendBase" : "trendGrid",
      }));
      const lbl = mk("text", {
        x: padL - 12, y: (ty + 4).toFixed(1),
        "text-anchor": "end", class: "trendAxis",
      });
      lbl.textContent = String(tick);
      s.append(lbl);
    }

    // Smooth cubic bezier curve path
    const coords = points.map((p, i) => ({ x: x(i), y: y(p.score), p, i }));
    const buildCurve = (pts) => {
      if (pts.length < 2) return "";
      let d = `M${pts[0].x.toFixed(1)} ${pts[0].y.toFixed(1)}`;
      for (let i = 0; i < pts.length - 1; i++) {
        const a = pts[i], b = pts[i + 1];
        const mx = ((a.x + b.x) / 2).toFixed(1);
        d += ` C${mx} ${a.y.toFixed(1)} ${mx} ${b.y.toFixed(1)} ${b.x.toFixed(1)} ${b.y.toFixed(1)}`;
      }
      return d;
    };
    const linePath = buildCurve(coords);
    const baseY = y(min).toFixed(1);
    const areaPath = `${linePath} L${coords[coords.length - 1].x.toFixed(1)} ${baseY} L${coords[0].x.toFixed(1)} ${baseY} Z`;

    // Area fill (explicitly stroke:none)
    s.append(mk("path", { d: areaPath, fill: "url(#vl-trend-area)", stroke: "none", class: "trendArea" }));
    // Glowing curve stroke
    s.append(mk("path", { d: linePath, fill: "none", stroke: "url(#vl-trend-line)", class: "trendLine", filter: "url(#vl-trend-glow)" }));

    const showAllVals = points.length <= 12;
    const xStep = Math.max(1, Math.ceil(points.length / 6));
    coords.forEach(({ x: px, y: py, p, i }) => {
      const isLast = i === coords.length - 1;
      // Subtle vertical guide down to baseline
      s.append(mk("line", {
        x1: px.toFixed(1), x2: px.toFixed(1), y1: py.toFixed(1), y2: baseY,
        class: isLast ? "trendGuide trendGuideLast" : "trendGuide",
      }));
      // Outer halo + crisp point dot
      s.append(mk("circle", { cx: px.toFixed(1), cy: py.toFixed(1), r: isLast ? "11" : "8", class: isLast ? "trendHalo trendHaloLast" : "trendHalo" }));
      const dot = mk("circle", { cx: px.toFixed(1), cy: py.toFixed(1), r: isLast ? "5.5" : "4.5", class: isLast ? "trendDot trendDotLast" : "trendDot" });
      const title = mk("title");
      title.textContent = `${p.label || t("Report", "گزارش")}: ${p.score}/100`;
      dot.append(title);
      s.append(dot);

      // Pill badge value label above point
      if (showAllVals || i === 0 || isLast) {
        const valText = String(Math.round(p.score));
        const pillW = Math.max(30, valText.length * 9 + 14);
        const pillH = 21;
        const pillY = py > padT + 12 ? py - 32 : py + 12;
        s.append(mk("rect", {
          x: (px - pillW / 2).toFixed(1), y: pillY.toFixed(1),
          width: pillW, height: pillH, rx: pillH / 2,
          class: isLast ? "trendPill trendPillLast" : "trendPill",
        }));
        const val = mk("text", {
          x: px.toFixed(1), y: (pillY + 14.5).toFixed(1),
          "text-anchor": "middle",
          class: isLast ? "trendValue trendValueLast" : "trendValue",
        });
        val.textContent = valText;
        s.append(val);
      }

      // Clean X-axis label
      if (i === 0 || isLast || i % xStep === 0) {
        const rawLabel = String(p.label || `#${i + 1}`);
        const shortLabel = rawLabel.length > 16 ? rawLabel.slice(0, 15) + "…" : rawLabel;
        const xl = mk("text", {
          x: px.toFixed(1), y: String(h - 12),
          "text-anchor": "middle", class: "trendLabelX",
        });
        xl.textContent = shortLabel;
        s.append(xl);
      }
    });
    return s;
  }
  function trendSummary(entries) {
    const points = entries.filter((e) => typeof e.score === "number");
    if (points.length < 2) return null;
    const latest = points[points.length - 1].score;
    const first = points[0].score;
    const delta = Math.round(latest - first);
    const avg = Math.round(points.reduce((s, p) => s + p.score, 0) / points.length);
    const peak = Math.round(Math.max(...points.map((p) => p.score)));
    const deltaTone = delta > 0 ? "up" : delta < 0 ? "down" : "flat";
    const deltaText = delta > 0 ? `+${delta}` : String(delta);
    const chip = (label, value, extraClass) => {
      const val = el("b", "trendStatVal", value);
      val.dir = "ltr";
      return el("div", "trendStat " + (extraClass || ""), el("span", "trendStatLabel", label), val);
    };
    return el(
      "div",
      "trendSummary",
      chip(t("Latest score", "آخرین امتیاز"), `${Math.round(latest)}/100`, "latest"),
      chip(t("Change", "تغییر کلی"), deltaText, deltaTone),
      chip(t("Average", "میانگین"), String(avg), ""),
      chip(t("Best", "بهترین"), String(peak), ""),
    );
  }
  function historyPanel(recorded) {
    const panel = el("section", "panel historyPanel");
    panel.id = "history";
    panel.append(el("div", "heading", el("h2", "", ico3d("history", 30, "M4 12a8 8 0 1 0 2.3-5.6M4 4v5h5M12 8v5l3 2"), t("Recent reports and health trend", "گزارش‌های اخیر و روند سلامت"))));
    const note = el("p", "muted panelNote", t(
      "Stored only in this browser on this device when local storage is available. No report history is uploaded.",
      "فقط در همین مرورگر و روی همین دستگاه ذخیره می‌شود، در صورت دسترسی به حافظهٔ محلی. هیچ تاریخچه‌ای آپلود نمی‌شود.",
    ));
    panel.append(note);
    if (!recorded.ok) {
      panel.append(el("p", "muted", t("Local storage is unavailable in this context; report history cannot be saved here.", "حافظهٔ محلی در این زمینه در دسترس نیست؛ تاریخچه در اینجا ذخیره نمی‌شود.")));
      return panel;
    }
    const list = recorded.list || [];
    const chart = trendSvg(list);
    if (chart) {
      const wrap = el("div", "trendWrap");
      const summary = trendSummary(list);
      if (summary) wrap.append(summary);
      wrap.append(chart);
      panel.append(wrap);
    } else panel.append(el("p", "muted", t("Open at least two scored reports in this browser to draw a real trend line.", "برای رسم خط روند واقعی، دست‌کم دو گزارش امتیازدار را در همین مرورگر باز کنید.")));
    const rows = el("div", "historyList");
    for (const item of [...list].reverse()) {
      const current = item.key === reportFingerprint();
      const meta = el("div", "historyMeta");
      const modeChip = el("span", "historyChip mode", String(item.mode || "scan").toUpperCase());
      modeChip.dir = "ltr";
      const scoreChip = el("span", "historyChip score", item.score != null ? `${item.score}/100` : t("not scored", "بدون امتیاز"));
      scoreChip.dir = item.score != null ? "ltr" : "auto";
      const findingsChip = el("span", "historyChip findings", `${num(item.findings)} ${t("findings", "یافته")}`);
      meta.append(modeChip, scoreChip, findingsChip);
      rows.append(el("div", "historyRow" + (current ? " current" : ""),
        el("strong", "historyLabel", item.label || t("Project", "پروژه")),
        meta,
        current ? el("span", "status current", t("this report", "همین گزارش")) : el("span", "historySpacer"),
      ));
    }
    if (!list.length) rows.append(el("p", "muted", t("No saved reports yet.", "هنوز گزارشی ذخیره نشده است.")));
    const clear = btn("action historyClearBtn", () => {
      storageSet(HISTORY_KEY, null);
      const was = loadHistory();
      storageSet(HISTORY_KEY, JSON.stringify(was.filter((x) => x.key === reportFingerprint())));
      panel.replaceWith(historyPanel({ list: loadHistory(), ok: true }));
    }, t("Clear saved history", "پاک کردن تاریخچه"));
    panel.append(rows, el("div", "historyFooter", clear));
    return panel;
  }

  // ---- selection and export toolbar ---------------------------------------
  function selectionBar() {
    const bar = el("div", "selectionBar");
    const info = el("span", "selectionInfo");
    const refresh = () => {
      const boxes = [...document.querySelectorAll("input[data-finding-select]")];
      const n = boxes.filter((b) => b.checked).length;
      info.textContent = n ? t(`${num(n)} finding(s) selected for AI chat`, `${num(n)} یافته برای چت AI انتخاب شده`) : t("Select findings to focus the AI chat on them", "یافته‌هایی را برای تمرکز چت AI انتخاب کنید");
    };
    const setAll = (on) => {
      document.querySelectorAll("input[data-finding-select]").forEach((box) => {
        if (box.checked !== on) {
          box.checked = on;
          box.dispatchEvent(new Event("change", { bubbles: true }));
        }
      });
      refresh();
    };
    bar.append(
      info,
      btn("action", () => setAll(true), t("Select visible", "انتخاب موارد نمایان")),
      btn("action", () => setAll(false), t("Clear selection", "پاک کردن انتخاب")),
    );
    refresh();
    return bar;
  }

  function exportActions() {
    const wrap = el("div", "exportActions");
    const mdLabel = t("Summary report", "گزارش خلاصه");
    const jsonLabel = t("Full JSON", "JSON کامل");
    const mdBtn = btn("action", () => downloadText("vibelint-summary.md", summaryMarkdown(), "text/markdown;charset=utf-8"), ico3d("summary", 20, "M6 3h8l4 4v14H6zM14 3v5h4M9 13h6M9 17h4"), el("span", "", mdLabel));
    mdBtn.title = mdLabel;
    mdBtn.setAttribute("aria-label", mdLabel);
    const jsonBtn = btn("action", () => downloadText("vibelint-full.json", JSON.stringify(data, null, 2), "application/json"), ico3d("download", 20, "M12 3v12m-5-5 5 5 5-5M4 16v5h16v-5"), el("span", "", jsonLabel));
    jsonBtn.title = jsonLabel;
    jsonBtn.setAttribute("aria-label", jsonLabel);
    wrap.append(mdBtn, jsonBtn);
    return wrap;
  }

  function mount() {
    let app = document.getElementById("app");
    if (!app) return;
    // Remove legacy AI panel if chat.js has not mounted yet.
    app.querySelectorAll(".aiPanel").forEach((n) => n.remove());
    applyTheme(storageGet(HEALTH_KEY) === "dark" ? "dark" : "light");
    const recorded = recordHistory();
    const main = app.querySelector("main");
    if (!main) return;
    const topbarActions = app.querySelector("header .actions");
    if (topbarActions && !topbarActions.querySelector(".themeToggle")) {
      topbarActions.prepend(themeButton());
    }
    if (topbarActions && !topbarActions.querySelector(".exportActions")) {
      const printBtn = topbarActions.querySelector(".print");
      const ex = exportActions();
      if (printBtn) topbarActions.insertBefore(ex, printBtn);
      else topbarActions.append(ex);
    }
    // Sections are keyed by id so re-mounts replace them in place.
    const place = (id, node, anchor, before) => {
      const old = document.getElementById(id);
      if (old) old.remove();
      if (!node) return;
      if (anchor && anchor.parentNode === main) {
        if (before) main.insertBefore(node, anchor);
        else anchor.after(node);
      } else main.append(node);
    };
    const hero = main.querySelector(".hero");
    const projectsPanel = document.getElementById("projects");
    const health = document.getElementById("health");
    const coverage = document.getElementById("coverage");
    const findingsPanel = document.getElementById("findings");
    place("comparison", comparisonPanel(), hero, false);
    place("scope", scopePanel(), projectsPanel || health, false);
    place("languages", languagePanel(), coverage || health, false);
    place("file-tree", fileTreePanel(), findingsPanel, true);
    place("history", historyPanel(recorded), findingsPanel, true);
    if (findingsPanel) {
      let bar = findingsPanel.querySelector(".selectionBar");
      if (bar) bar.remove();
      const head = findingsPanel.querySelector(".heading");
      bar = selectionBar();
      if (head) head.after(bar);
      else findingsPanel.prepend(bar);
    }
    // Update findings count messaging after selection if needed.
  }

  document.addEventListener("vibelint:selection", () => {
    const info = document.querySelector(".selectionInfo");
    if (!info) return;
    const n = document.querySelectorAll("input[data-finding-select]:checked").length;
    info.textContent = n ? t(`${num(n)} finding(s) selected for AI chat`, `${num(n)} یافته برای چت AI انتخاب شده`) : t("Select findings to focus the AI chat on them", "یافته‌هایی را برای تمرکز چت AI انتخاب کنید");
  });

  mount();
  let queued = false;
  const observer = new MutationObserver(() => {
    if (queued) return;
    queued = true;
    requestAnimationFrame(() => {
      queued = false;
      mount();
    });
  });
  const app = document.getElementById("app");
  if (app) observer.observe(app, { childList: true });
})();
