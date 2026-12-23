// VibeLint AI chat workspace. Offline first: nothing leaves the page until the
// exact payload is shown and the user confirms. The module is independent of
// the dashboard closure and reads the embedded report JSON directly.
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
  const snippets = data.snippets && typeof data.snippets === "object" ? data.snippets : {};
  const AI_URL = "https://vibelint.zyrondev.ir/v1/review";
  const RULES = ["DEAD001", "DEAD002", "DUP001", "CPLX001", "DEP001", "DEP002"];
  const SAFE_EVIDENCE = new Set([
    "complexity", "counting", "language", "language-family", "visibility", "references",
    "reachable-path", "structural match", "tokens", "excluded-evidence", "coverage",
    "imports", "excluded", "self-reference", "uncertain", "caveat",
  ]);
  const MAX_MESSAGE_CHARS = 4000;
  const MAX_SNIPPET_CHARS = 4000;
  const MAX_SNIPPET_LINES = 60;
  const STORE_PERSIST = "vibelint.chat.persist";
  const ACTIONS = [
    {
      id: "smart",
      title: ["Smart analysis", "تحلیل هوشمند"],
      hint: ["Overall project health and top priorities", "وضعیت کلی پروژه و اولویت‌های اصلی"],
      icon: [
        { tag: "path", d: "M12 3l1.9 5.1L19 10l-5.1 1.9L12 17l-1.9-5.1L5 10l5.1-1.9z", fill: "currentColor", fillOpacity: "0.18", stroke: "none" },
        { tag: "path", d: "M12 3l1.9 5.1L19 10l-5.1 1.9L12 17l-1.9-5.1L5 10l5.1-1.9z" },
        { tag: "path", d: "M19 15l.8 2.2L22 18l-2.2.8L19 21l-.8-2.2L16 18l2.2-.8z" },
      ],
      prompt: ["Give me a smart assessment of this project and the best next steps.", "یک تحلیل هوشمند از وضعیت این پروژه و بهترین قدم‌های بعدی بده."],
    },
    {
      id: "fix",
      title: ["Fix problems", "رفع مشکلات"],
      hint: ["Safe fixes with short code examples", "اصلاح ایمن همراه با نمونه کد کوتاه"],
      icon: [
        { tag: "path", d: "M14.7 6.3a4 4 0 0 0 5 5l-9.2 9.2a2.1 2.1 0 0 1-3-3l9.2-9.2a4 4 0 0 0-2-2z", fill: "currentColor", fillOpacity: "0.16", stroke: "none" },
        { tag: "path", d: "M14.7 6.3a1 1 0 0 0 0 1.4l1.6 1.6a1 1 0 0 0 1.4 0l3.77-3.77a6 6 0 0 1-7.94 7.94l-6.91 6.91a2.12 2.12 0 0 1-3-3l6.91-6.91a6 6 0 0 1 7.94-7.94l-3.76 3.76z" },
      ],
      prompt: ["Suggest safe fixes for the most important findings, with short code examples and verification steps.", "برای مهم‌ترین یافته‌ها اصلاح ایمن همراه با نمونه کد کوتاه و روش تأیید پیشنهاد بده."],
    },
    {
      id: "prompt",
      title: ["Build a prompt", "تولید پرامپت"],
      hint: ["Ready-to-paste prompt for a coding agent", "پرامپت آماده برای ایجنت برنامه‌نویسی"],
      icon: [
        { tag: "rect", x: "3", y: "4", width: "18", height: "16", rx: "3", fill: "currentColor", fillOpacity: "0.14", stroke: "none" },
        { tag: "rect", x: "3", y: "4", width: "18", height: "16", rx: "3" },
        { tag: "path", d: "M7.5 9.5L10.5 12l-3 2.5M12.5 14.5h4" },
      ],
      prompt: ["Write a ready-to-paste prompt for a coding agent to work on these findings safely.", "یک پرامپت آماده برای ایجنت برنامه‌نویسی بنویس تا این یافته‌ها را با ایمنی اصلاح کند."],
    },
    {
      id: "performance",
      title: ["Improve performance", "بهینه‌سازی عملکرد"],
      hint: ["Complexity, duplicates and dependency hints", "پیچیدگی، تکرار و وابستگی‌ها"],
      icon: [
        { tag: "path", d: "M13 2L4 14h7l-1 8 10-12h-7z", fill: "currentColor", fillOpacity: "0.18", stroke: "none" },
        { tag: "path", d: "M13 2L4 14h7l-1 8 10-12h-7z" },
      ],
      prompt: ["Review performance risks and suggest practical improvements.", "ریسک‌های عملکردی را بررسی کن و بهبودهای عملی پیشنهاد بده."],
    },
    {
      id: "security",
      title: ["Security review", "بررسی امنیت"],
      hint: ["Infer risks from supplied report data only", "بررسی ریسک‌ها فقط بر پایه داده‌های گزارش"],
      icon: [
        { tag: "path", d: "M12 2.5l8 3v6.2c0 4.8-3.4 8.2-8 9.8-4.6-1.6-8-5-8-9.8V5.5z", fill: "currentColor", fillOpacity: "0.16", stroke: "none" },
        { tag: "path", d: "M12 2.5l8 3v6.2c0 4.8-3.4 8.2-8 9.8-4.6-1.6-8-5-8-9.8V5.5z" },
        { tag: "path", d: "M8.8 12.2l2.2 2.2 4.4-4.6" },
      ],
      prompt: ["Review the security risks that can be inferred from this report and tell me what must be checked locally.", "ریسک‌های امنیتی قابل استنتاج از این گزارش را بررسی کن و بگو چه چیزهایی باید به‌صورت محلی بررسی شوند."],
    },
    {
      id: "quality",
      title: ["Score and quality", "ارزیابی کیفیت"],
      hint: ["Explain the score and improvement plan", "توضیح امتیاز و برنامه بهبود"],
      icon: [
        { tag: "rect", x: "4", y: "12", width: "3.5", height: "8", rx: "1.2", fill: "currentColor", fillOpacity: "0.2", stroke: "none" },
        { tag: "rect", x: "10.25", y: "7", width: "3.5", height: "13", rx: "1.2", fill: "currentColor", fillOpacity: "0.2", stroke: "none" },
        { tag: "rect", x: "16.5", y: "4", width: "3.5", height: "16", rx: "1.2", fill: "currentColor", fillOpacity: "0.2", stroke: "none" },
        { tag: "path", d: "M4 20V13.2a1.2 1.2 0 0 1 1.2-1.2h1.1a1.2 1.2 0 0 1 1.2 1.2V20M10.25 20V8.2a1.2 1.2 0 0 1 1.2-1.2h1.1a1.2 1.2 0 0 1 1.2 1.2V20M16.5 20V5.2A1.2 1.2 0 0 1 17.7 4h1.1A1.2 1.2 0 0 1 20 5.2V20" },
      ],
      prompt: ["Explain this quality score and give a practical improvement plan.", "این امتیاز کیفیت را توضیح بده و یک برنامهٔ بهبود عملی ارائه کن."],
    },
  ];

  const state = {
    action: "custom",
    messages: [],
    loading: false,
    controller: null,
    lastPayload: null,
    lastUserText: "",
    cancel: false,
    confirming: false,
    pending: null,
    selected: new Set(),
    project: "",
    language: "",
    module: "",
    maxFindings: 8,
    includeSnippets: true,
    persist: false,
    root: null,
    thread: null,
    composer: null,
    input: null,
    sendBtn: null,
    stopBtn: null,
    status: null,
    selectionChip: null,
    quickButtons: new Map(),
    dialog: null,
    previewPre: null,
    consent: null,
    dialogSend: null,
    dialogHint: null,
    fa: false,
  };


  const t = (en, fa) => (state.fa ? fa : en);
  const num = (n) => Number(n || 0).toLocaleString(state.fa ? "fa-IR" : "en");

  function localeTag() {
    return state.fa ? "fa" : "en";
  }
  function reportKey() {
    const seed = [
      localeTag(), data.mode, data.base_revision || "", data.tool_version,
      data.health && data.health.score != null ? data.health.score : "na",
      findings.length, (data.coverage && data.coverage.analyzed) || 0,
      findings.slice(0, 5).map((f) => f.id).join(","),
    ].join("|");
    let h = 2166136261;
    for (let i = 0; i < seed.length; i++) {
      h ^= seed.charCodeAt(i);
      h = Math.imul(h, 16777619);
    }
    return (h >>> 0).toString(36);
  }
  function storageGet(key) {
    try {
      return localStorage.getItem(key);
    } catch {
      return null;
    }
  }

  const chatKey = "vibelint.chat.v1." + reportKey();

  function safeMessage(m) {
    return {role:m.role, content:redact(m.content), error:Boolean(m.error || m.streaming), stopped:Boolean(m.stopped), interrupted:Boolean(m.interrupted || m.streaming), action:m.action, continuation:Boolean(m.continuation)};
  }
  function loadPersisted() {
    state.persist = storageGet(STORE_PERSIST) === "1";
    if (!state.persist) return;
    try {
      const raw = JSON.parse(storageGet(chatKey) || "[]");
      if (Array.isArray(raw)) {
        state.messages = raw
          .filter((m) => m && (m.role === "user" || m.role === "assistant") && typeof m.content === "string")
          .slice(-40).map(safeMessage);
        savePersisted();
      }
    } catch {
      state.messages = [];
    }
  }
  function savePersisted() {
    if (!state.persist) return;
    storageSet(chatKey, JSON.stringify(state.messages.slice(-40).map(safeMessage)));
  }

  // ---- DOM helpers ---------------------------------------------------------


  function spark(size) {
    return svg(ACTIONS[0].icon, size);
  }
  function svg(spec, size) {
    const ns = "http://www.w3.org/2000/svg";
    const s = document.createElementNS(ns, "svg");
    s.setAttribute("viewBox", "0 0 24 24");
    s.setAttribute("aria-hidden", "true");
    s.setAttribute("fill", "none");
    s.setAttribute("stroke", "currentColor");
    s.setAttribute("stroke-width", "1.85");
    s.setAttribute("stroke-linecap", "round");
    s.setAttribute("stroke-linejoin", "round");
    if (size) {
      s.setAttribute("width", size);
      s.setAttribute("height", size);
    }
    const items = Array.isArray(spec) ? spec : [{ tag: "path", d: spec }];
    for (const item of items) {
      const node = document.createElementNS(ns, item.tag || "path");
      for (const [k, v] of Object.entries(item)) {
        if (k === "tag") continue;
        const attr = k === "fillOpacity" ? "fill-opacity" : k === "strokeWidth" ? "stroke-width" : k;
        node.setAttribute(attr, v);
      }
      s.append(node);
    }
    return s;
  }
  function iconButton(label, path, fn) {
    const b = btn("chatIconBtn", fn, svg(path, 17));
    b.setAttribute("aria-label", label);
    b.title = label;
    return b;
  }

  // ---- payload safety (mirrors the gateway contract) -----------------------
  function redactLine(line) {
    let s = stripControl(line);
    s = s.replace(/(\bauthorization["']?\s*[:=]\s*)(?:basic|bearer)\s+[^\s,;}]+/gi, "$1[REDACTED]");
    if (/-----BEGIN[A-Z ]*PRIVATE KEY-----/.test(s)) return "[REDACTED PRIVATE KEY]";
    s = s.replace(/\b(?:cfut_|github_pat_|gh[pousr]_|sk[-_]|xox[baprs]-)[A-Za-z0-9_-]{8,}/g, "[REDACTED]");
    s = s.replace(/\bBearer\s+[A-Za-z0-9._~+/=-]{8,}/gi, "Bearer [REDACTED]");
    s = s.replace(/\bAKIA[A-Z0-9]{16}\b/g, "[REDACTED]");
    s = s.replace(/(\b(?:[\w.-]{0,64}(?:password|passwd|secret|token|api[_-]?key|access[_-]?key|private[_-]?key)|authorization|pwd)["']?\s*[:=]\s*)(?:"(?:\\.|[^"\\])*"?|'(?:\\.|[^'\\])*'?|`[^`]*`?|[^\s,;}]+)/gi, "$1[REDACTED]");
    s = s.replace(/([a-z][a-z0-9+.-]*:\/\/)[^/@\s]+@/gi, "$1[REDACTED]");
    return s;
  }
  function privateKeyStart(line) {
    const idx = line.indexOf("-----BEGIN");
    if (idx < 0) return -1;
    return line.slice(idx).includes("PRIVATE KEY") ? idx : -1;
  }
  function privateKeyEnd(line) {
    const idx = line.indexOf("-----END");
    if (idx < 0) return -1;
    return line.slice(idx).includes("PRIVATE KEY") ? idx : -1;
  }
  function redact(text) {
    const lines = String(text).split(/\r?\n/);
    const out = [];
    let inPrivateKey = false;
    for (const line of lines) {
      if (inPrivateKey) {
        if (privateKeyEnd(line) >= 0) {
          inPrivateKey = false;
        }
        continue;
      }
      const start = privateKeyStart(line);
      if (start >= 0) {
        const prefix = redactLine(line.slice(0, start));
        out.push(prefix + "[REDACTED PRIVATE KEY]");
        if (privateKeyEnd(line.slice(start)) < 0) {
          inPrivateKey = true;
        }
        continue;
      }
      out.push(redactLine(line));
    }
    return out.join("\n");
  }
  function stripControl(text) {
    return String(text).replace(/[\u0000-\u0008\u000b\u000c\u000e-\u001f\u007f-\u009f\u061c\u200e\u200f\u202a-\u202e\u2066-\u2069]/g, "");
  }
  function truncate(text, max) {
    const s = String(text);
    return s.length > max ? s.slice(0, max - 1) + "…" : s;
  }
  function activeFinding(f) {
    return f && f.status !== "resolved" && f.status !== "unknown";
  }
  const languageByExt = {
    rs: "rust", ts: "typescript", tsx: "tsx", js: "javascript", jsx: "jsx", mjs: "javascript", cjs: "javascript",
    py: "python", pyi: "python", go: "go", java: "java", vue: "vue", svelte: "svelte", html: "html", htm: "html",
    css: "css", scss: "css", sass: "css", less: "css", sql: "sql", json: "json", jsonc: "json", yaml: "yaml",
    yml: "yaml", toml: "toml", xml: "xml", md: "markdown", markdown: "markdown", c: "c", h: "c", cpp: "cpp",
    cxx: "cpp", hpp: "cpp", hh: "cpp", cs: "csharp", php: "php", phtml: "php", rb: "ruby", kt: "kotlin",
    kts: "kotlin", swift: "swift", dart: "dart", lua: "lua", scala: "scala", sh: "shell", bash: "shell",
    ps1: "powershell", psd1: "powershell", psm1: "powershell",
  };
  function languageFor(path) {
    const lower = String(path || "").toLowerCase();
    const name = lower.split("/").pop() || "";
    if (name === "dockerfile" || name.startsWith("dockerfile.")) return "dockerfile";
    if (["makefile", "gnumakefile", "cmakelists.txt"].includes(name)) return "build";
    const ext = name.includes(".") ? name.split(".").pop() : "";
    return languageByExt[ext] || "text";
  }

  function findingPayload(f) {
    const evidence = [];
    for (const item of f.evidence || []) {
      if (!SAFE_EVIDENCE.has(item.kind)) continue;
      const clean = truncate(stripControl(redact(String(item.detail || ""))), 200);
      if (clean.trim()) evidence.push(clean);
      if (evidence.length === 3) break;
    }
    const out = {
      rule: f.rule_id,
      severity: f.severity,
      confidence: f.confidence,
      category: f.category || categoryFor(f.rule_id),
      status: f.status === "introduced" || f.status === "existing" ? f.status : "current",
      evidence,
    };
    const measurements = {};
    for (const item of f.evidence || []) {
      if (item.kind !== "complexity") continue;
      const detail = String(item.detail || "");
      const cyc = /cyclomatic score (\d+)/.exec(detail);
      const thr = /strictly above (\d+)/.exec(detail);
      if (cyc) {
        const n = Number(cyc[1]);
        if (Number.isSafeInteger(n) && n >= 1 && n <= 1000000) measurements.cyclomatic = n;
      }
      if (thr) {
        const n = Number(thr[1]);
        if (Number.isSafeInteger(n) && n >= 1 && n <= 1000000) measurements.threshold = n;
      }
    }
    if (f.rule_id === "DUP001" && (f.related_locations || []).length) {
      measurements.copies = Math.min(1000000, f.related_locations.length + 1);
    }
    if (Object.keys(measurements).length) out.measurements = measurements;
    return out;
  }
  function countsFor(list) {
    return RULES.map((rule) => {
      let active = 0;
      let introduced = 0;
      for (const f of list) {
        if (f.rule_id !== rule || !activeFinding(f)) continue;
        active += 1;
        if (f.status === "introduced") introduced += 1;
      }
      return [active, introduced];
    });
  }
  function inScope(f) {
    const p = String(f.location && f.location.path || "");
    if (state.module) {
      const prefix = state.module.replace(/\\/g, "/").replace(/^\.\//, "").replace(/\/+$/, "");
      if (prefix && !p.startsWith(prefix + "/") && p !== prefix) return false;
    }
    if (state.language && languageFor(p) !== state.language) return false;
    if (state.project) {
      const target = projects.find((x) => (x.root || ".") === state.project || x.id === state.project || x.name === state.project);
      if (!target) return false;
      const root = target.root || "";
      if (root && p !== root && !p.startsWith(root + "/")) return false;
      if (!root) {
        // Root project owns files not covered by a more specific project root.
        for (const other of projects) {
          const r = other.root || "";
          if (r && (p === r || p.startsWith(r + "/"))) return false;
        }
      }
    }
    return true;
  }
  function scopedActive() {
    return findings.filter((f) => activeFinding(f) && inScope(f));
  }
  function priority(f) {
    const sev = { high: 3, medium: 2, low: 1 }[f.severity] || 0;
    const conf = { high: 3, medium: 2, low: 1 }[f.confidence] || 0;
    return sev * 10 + conf * 3 + (f.status === "introduced" ? 7 : 0) + (f.rule_id === "DUP001" ? 1 : 0);
  }
  function selectFindings(action, question) {
    const list = scopedActive();
    const chosen = list.filter((f) => state.selected.has(f.id));
    if (chosen.length) return chosen.slice(0, 12);
    const ranked = list.slice().sort((a, b) => priority(b) - priority(a));
    const lower = String(question || "").toLowerCase();
    const mentions = RULES.filter((r) => lower.includes(r.toLowerCase()) || lower.includes(r.slice(0, 4).toLowerCase()));
    let picked;
    if (mentions.length) {
      picked = ranked.filter((f) => mentions.includes(f.rule_id));
      if (picked.length < 4) picked = picked.concat(ranked.filter((f) => !picked.includes(f)));
    } else if (action === "performance") {
      picked = ranked.filter((f) => f.category === "complexity" || f.category === "duplicates" || f.category === "deps");
    } else if (action === "security") {
      picked = ranked.filter((f) => f.severity === "high" || f.confidence === "high");
    } else if (action === "quality") {
      picked = ranked;
    } else {
      picked = ranked;
    }
    if (!picked.length) picked = ranked;
    return picked.slice(0, Math.min(12, Math.max(2, state.maxFindings)));
  }
  function buildContext(action, question) {
    const list = selectFindings(action, question);
    const outFindings = [];
    const seen = new Set();
    for (const f of list) {
      const payload = findingPayload(f);
      if (f.rule_id === "DUP001") {
        const key = JSON.stringify(payload);
        if (seen.has(key)) continue;
        seen.add(key);
      }
      outFindings.push(payload);
      if (outFindings.length >= Math.min(12, Math.max(2, state.maxFindings))) break;
    }
    const outSnippets = [];
    if (state.includeSnippets) {
      for (const f of list) {
        const snip = snippets[f.id];
        if (!snip || !Array.isArray(snip.lines) || !snip.lines.length) continue;
        const raw = snip.lines.join("\n");
        const clean = truncate(stripControl(redact(raw)), MAX_SNIPPET_CHARS);
        const lines = clean.split("\n").slice(0, MAX_SNIPPET_LINES);
        if (!lines.length || !clean.trim()) continue;
        let language = languageFor(snip.language || snip.path || "");
        if (["other", "text"].includes(language)) language = "text";
        const payload = { language, start_line: Math.max(1, Number(snip.start_line) || 1), code: lines.join("\n") };
        // Reuse an identical snippet only once.
        if (outSnippets.some((s) => s.start_line === payload.start_line && s.code === payload.code && s.language === payload.language)) continue;
        outSnippets.push(payload);
        if (outSnippets.length >= 3) break;
      }
    }
    return {
      context: { counts: countsFor(scopedActive()), findings: outFindings, snippets: outSnippets },
      chosen: list,
      omitted: Math.max(0, scopedActive().length - list.length),
    };
  }
  function historyText(message) {
    const clean = stripControl(redact(message.content));
    if (message.role !== "assistant" || clean.length <= MAX_MESSAGE_CHARS) return truncate(clean, MAX_MESSAGE_CHARS);
    // Keep both the introduction and the end when a previous reply is long.
    return clean.slice(0, 980).replace(/[\uD800-\uDBFF]$/, "") + "\n[…]\n" +
      clean.slice(-3000).replace(/^[\uDC00-\uDFFF]/, "");
  }

  function buildPayload(action, question, history, continuing = false) {
    const ctx = buildContext(action, question);
    const messages = history
      .filter((m, i) => {
        if (m.error || m.streaming || m.stopped) return false;
        const next = history[i + 1];
        return m.role !== "user" || !next || !(next.error || next.streaming || next.stopped);
      })
      .slice(-12)
      .map((m) => ({ role: m.role === "assistant" ? "assistant" : "user", content: historyText(m) }))
      .filter((m) => m.content.trim());
    const last = messages[messages.length - 1];
    if (!last || last.role !== "user") messages.push({ role: "user", content: truncate(redact(question), MAX_MESSAGE_CHARS) });
    if (data.comparison) {
      const c = data.comparison;
      const a = c.base || {}, b = c.current || {};
      const brief = [
        "Snapshot comparison facts (local, computed without Git):",
        `health ${a.health_score ?? "n/a"} -> ${b.health_score ?? "n/a"}`,
        `findings ${a.total_findings ?? 0} -> ${b.total_findings ?? 0}`,
        `${c.new_findings ?? 0} new, ${c.fixed_findings ?? 0} fixed, ${c.remaining_findings ?? 0} remaining`,
        `files +${c.added_files ?? 0} -${c.removed_files ?? 0} ~${c.changed_files ?? 0}`,
      ].join("; ");
      const target = messages[messages.length - 1];
      if (target.role === "user" && !target.content.includes("Snapshot comparison facts")) {
        target.content = truncate(target.content + "\n\n" + brief + ".", MAX_MESSAGE_CHARS);
      }
    }
    // Keep alternating roles acceptable and last message from the user.
    const obj = {
      level: "chat",
      lang: localeTag(),
      mode: data.mode === "diff" || data.mode === "compare" ? "diff" : "scan",
      messages,
      context: ctx.context,
      action,
      stream: true,
    };
    const bytes = new TextEncoder();
    const tooLarge = () => bytes.encode(JSON.stringify(obj)).length > 32768;
    const context = obj.context;
    const previous = messages.length;
    while (messages.length > 1 && (messages[0].role !== "user" || (tooLarge() && (!continuing || messages.length > 3)))) messages.shift();
    const originalSnippets = context.snippets.length;
    const originalFindings = context.findings.length;
    while (context.snippets.length && tooLarge()) context.snippets.pop();
    while (context.findings.length && tooLarge()) {
      context.findings.pop();
      ctx.omitted++;
    }
    const reduced = history.some(m => m.content.length > MAX_MESSAGE_CHARS) || history.length > 12 || previous !== messages.length || originalSnippets !== context.snippets.length ||
      originalFindings !== context.findings.length;
    return { obj, action, json: JSON.stringify(obj), ctx, reduced, tooLarge: tooLarge() };
  }

  // ---- markdown and code highlighting -------------------------------------
  const KEYWORDS = new Set(("abstract and as async await begin bool boolean break by byte case catch char class const continue crate def default defer del delete do double elif else elseif end enum except export extends extern false final finally fn for foreach from fun func funcs function global go goto if impl import in include instanceof int interface is lambda let loop map match mod module mut namespace new nil none nonlocal not null or package private proc protected pub public raise range readonly record ref return select self set short static struct super switch template then this throw throws trait true try type typedef typeof uint undefined union unsafe use using val var void volatile when where while with yield").split(" "));
  const HASH_COMMENT_LANGS = new Set(["python", "ruby", "shell", "bash", "sh", "yaml", "yml", "toml", "dockerfile", "build", "powershell", "ps1", "php", "perl", "r", "makefile"]);
  function keywordSetFor() {
    return KEYWORDS;
  }
  function highlightInto(parent, code, lang) {
    const kw = keywordSetFor(lang);
    const allowHash = HASH_COMMENT_LANGS.has(String(lang || "").toLowerCase());
    const tokenRe = allowHash
      ? /(\/\*[\s\S]*?\*\/|\/\/[^\n]*|#[^\n]*|<!--[\s\S]*?-->|"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|`(?:\\.|[^`\\])*`|\b\d+(?:\.\d+)?\b|\b[A-Za-z_$][\w$]*\b)/g
      : /(\/\*[\s\S]*?\*\/|\/\/[^\n]*|<!--[\s\S]*?-->|"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|`(?:\\.|[^`\\])*`|\b\d+(?:\.\d+)?\b|\b[A-Za-z_$][\w$]*\b)/g;
    let last = 0;
    let m;
    while ((m = tokenRe.exec(code))) {
      if (m.index > last) parent.append(document.createTextNode(code.slice(last, m.index)));
      const tok = m[0];
      let cls = "";
      if (tok.startsWith("//") || tok.startsWith("/*") || tok.startsWith("<!--") || (allowHash && tok.startsWith("#"))) cls = "tok-com";
      else if (tok.startsWith('"') || tok.startsWith("'") || tok.startsWith("`")) cls = "tok-str";
      else if (/^\d/.test(tok)) cls = "tok-num";
      else if (kw.has(tok)) cls = "tok-kw";
      if (cls) parent.append(el("span", cls, tok));
      else parent.append(document.createTextNode(tok));
      last = m.index + tok.length;
    }
    if (last < code.length) parent.append(document.createTextNode(code.slice(last)));
  }
  function codeBlock(code, lang) {
    const wrap = el("div", "chatCode");
    const head = el("div", "chatCodeHead", el("span", "", lang || "text"));
    const copy = btn("chatCopySmall", async () => {
      await copyText(code, copy);
    }, t("Copy code", "کپی کد"));
    head.append(copy);
    const pre = el("pre", "", el("code"));
    pre.dir = "ltr";
    highlightInto(pre.firstChild, code.replace(/\n$/, ""), (lang || "").toLowerCase());
    wrap.append(head, pre);
    return wrap;
  }
  function inlineMarkdown(parent, text) {
    const re = /(`[^`\n]+`|\*\*[^*\n]+\*\*)/g;
    let last = 0;
    let m;
    while ((m = re.exec(text))) {
      if (m.index > last) parent.append(document.createTextNode(text.slice(last, m.index)));
      const tok = m[0];
      if (tok.startsWith("`")) parent.append(el("code", "inlineCode", tok.slice(1, -1)));
      else parent.append(el("strong", "", tok.slice(2, -2)));
      last = m.index + tok.length;
    }
    if (last < text.length) parent.append(document.createTextNode(text.slice(last)));
  }
  function renderMarkdown(target, source) {
    target.replaceChildren();
    const lines = String(source || "").replace(/\r\n?/g, "\n").split("\n");
    let i = 0;
    let paragraph = [];
    const flush = () => {
      if (!paragraph.length) return;
      const p = el("p", "");
      inlineMarkdown(p, paragraph.join(" "));
      target.append(p);
      paragraph = [];
    };
    while (i < lines.length) {
      const line = lines[i];
      const fence = /^```\s*([\w+#.-]*)\s*$/.exec(line);
      if (fence) {
        flush();
        const lang = fence[1] || "";
        const buf = [];
        i += 1;
        while (i < lines.length && !/^```\s*$/.test(lines[i])) {
          buf.push(lines[i]);
          i += 1;
        }
        i += 1;
        target.append(codeBlock(buf.join("\n"), lang));
        continue;
      }
      if (!line.trim()) {
        flush();
        i += 1;
        continue;
      }
      const heading = /^(#{1,4})\s+(.*)$/.exec(line);
      if (heading) {
        flush();
        const level = Math.min(4, heading[1].length);
        const h = el("h" + Math.max(3, level), "chatMdHeading");
        inlineMarkdown(h, heading[2]);
        target.append(h);
        i += 1;
        continue;
      }
      const bullet = /^\s*[-*]\s+(.*)$/.exec(line);
      if (bullet) {
        flush();
        const ul = el("ul", "chatMdList");
        while (i < lines.length && /^\s*[-*]\s+/.test(lines[i])) {
          const li = el("li", "");
          inlineMarkdown(li, lines[i].replace(/^\s*[-*]\s+/, ""));
          ul.append(li);
          i += 1;
        }
        target.append(ul);
        continue;
      }
      const ordered = /^\s*(\d+)[.)]\s+/.exec(line);
      if (ordered) {
        flush();
        const ol = el("ol", "chatMdList");
        ol.start = Number(ordered[1]);
        while (i < lines.length && /^\s*\d+[.)]\s+/.test(lines[i])) {
          const li = el("li", "");
          inlineMarkdown(li, lines[i].replace(/^\s*\d+[.)]\s+/, ""));
          ol.append(li);
          i += 1;
        }
        target.append(ol);
        continue;
      }
      if (/^\s*>\s?/.test(line)) {
        flush();
        const quote = el("blockquote", "chatQuote");
        const buf = [];
        while (i < lines.length && /^\s*>\s?/.test(lines[i])) {
          buf.push(lines[i].replace(/^\s*>\s?/, ""));
          i += 1;
        }
        inlineMarkdown(quote, buf.join(" "));
        target.append(quote);
        continue;
      }
      paragraph.push(line.trim());
      i += 1;
    }
    flush();
    if (!target.childNodes.length) target.append(el("p", "", t("No content.", "محتوایی ندارد.")));
  }

  async function copyText(text, button) {
    const original = button.textContent;
    try {
      await navigator.clipboard.writeText(text);
      button.textContent = t("Copied", "کپی شد");
    } catch {
      window.prompt(t("Copy this text", "این متن را کپی کنید"), text);
    }
    setTimeout(() => {
      if (button.isConnected) button.textContent = original;
    }, 1500);
  }

  // ---- preview dialog ------------------------------------------------------
  function ensureDialog() {
    if (state.dialog && state.dialog.isConnected) return state.dialog;
    const dlg = el("dialog", "chatDialog");
    dlg.id = "chat-preview-dialog";
    dlg.setAttribute("aria-labelledby", "chat-preview-title");
    const title = el("h2", "");
    title.id = "chat-preview-title";
    const summary = el("p", "chatPreviewSummary");
    summary.id = "chat-preview-summary";
    const pre = el("pre", "");
    pre.id = "ai-preview";
    pre.dir = "ltr";
    const hint = el("p", "aiHint");
    hint.id = "chat-preview-hint";
    const consent = el("input");
    consent.type = "checkbox";
    consent.id = "ai-consent";
    const consentText = el("span", "");
    consentText.id = "chat-preview-consent-label";
    const consentWrap = el("label", "chatConsent", consent, consentText);
    const cancel = btn("chatSecondary", () => dlg.close(), t("Cancel", "لغو"));
    const send = btn("chatPrimary", () => confirmDialog(), t("Send for AI review", "ارسال برای بررسی AI"));
    send.id = "ai-submit";
    send.disabled = true;
    consent.onchange = () => {
      send.disabled = !consent.checked;
    };
    dlg.append(
      el("div", "chatDialogHead", title, btn("chatIconBtn", () => dlg.close(), "×")),
      summary,
      el("h3", "", t("Exact data to send", "دادهٔ دقیق برای ارسال")),
      pre,
      hint,
      consentWrap,
      el("div", "chatDialogActions", cancel, send),
    );
    dlg.addEventListener("close", () => {
      state.pending = null;
      if (state.confirming) {
        state.confirming = false;
        return;
      }
      if (!state.loading && state.status) {
        state.status.textContent = t("Nothing was sent. Review the payload when you are ready.", "چیزی ارسال نشد. هر زمان آماده بودید، داده را بررسی کنید.");
      }
    });
    document.body.append(dlg);
    state.dialog = dlg;
    state.previewPre = pre;
    state.consent = consent;
    state.dialogSend = send;
    state.dialogHint = hint;
    state.dialogSummary = summary;
    state.consentLabel = consentText;
    return dlg;
  }
  function openPreview(payload, meta) {
    if (payload.tooLarge || !payload.obj.messages.length) {
      state.pending = null;
      setStatus(t("Shorten the question before sending.", "پیش از ارسال، سؤال را کوتاه‌تر کنید."),true);
      return;
    }
    const dlg = ensureDialog();
    dlg.querySelector("#chat-preview-title").textContent = t("Review before sending", "پیش از ارسال بررسی کنید");
    dlg.querySelector("h3").textContent = t("Exact request", "متن کامل درخواست");
    dlg.querySelector(".chatSecondary").textContent = t("Back", "بازگشت");
    dlg.querySelector(".chatIconBtn").setAttribute("aria-label",t("Close","بستن"));
    payload.continuation = Boolean(meta?.continuation);
    payload.regenerate = !!(meta && meta.regenerate);
    state.pending = payload;
    state.consent.checked = false;
    state.dialogSend.disabled = true;
    state.dialogSend.textContent = state.pending.regenerate
      ? t("Send and regenerate", "ارسال و تولید دوباره")
      : t("Send for AI review", "ارسال برای بررسی AI");
    state.previewPre.textContent = payload.json;
    const ctx = payload.ctx;
    const actionLabel = ACTIONS.find((a) => a.id === payload.action);
    const label = meta && meta.regenerate
      ? t("Regenerate", "تولید دوباره")
      : actionLabel
        ? t(actionLabel.title[0], actionLabel.title[1])
        : t("Question", "پرسش");
    state.dialogSummary.textContent = t(
      `Action: ${label}. ${num(payload.obj.context.findings.length)} finding(s) and ${num(payload.obj.context.snippets.length)} code snippet(s) are included. ${num(ctx.omitted)} scoped finding(s) are omitted.`,
      `کار: ${label}. ${num(payload.obj.context.findings.length)} یافته و ${num(payload.obj.context.snippets.length)} قطعه کد در داده هستند. ${num(ctx.omitted)} یافتهٔ دیگر حذف شده است.`,
    );
    if (payload.reduced) state.dialogSummary.textContent += t(
      " Older messages or optional context were removed to fit the request limit.",
      " برای رعایت سقف درخواست، بخشی از پیام‌های قدیمی یا داده‌های اختیاری حذف شد.");
    state.dialogHint.textContent = payload.obj.context.snippets.length
      ? t(
          "Secret-like values were redacted locally. Review every line; code snippets and your conversation leave this device only after you confirm.",
          "مقادیر حساس محلی پاک‌سازی شدند. همهٔ خطوط را ببینید؛ قطعه‌کدها و گفتگو فقط پس از تأیید شما از دستگاه خارج می‌شوند.",
        )
      : t(
          "No source code is included in this payload. Review the exact counts, findings and messages before sending.",
          "هیچ کد سورسی در این داده نیست. شمارش‌ها، یافته‌ها و پیام‌ها را پیش از ارسال ببینید.",
        );
    state.consentLabel.textContent = meta && meta.regenerate
      ? t("I reviewed this payload and consent to sending it again.", "این داده را دیدم و با ارسال دوبارهٔ آن موافقم.")
      : t("I reviewed the exact data above and consent to sending it.", "دادهٔ دقیق بالا را دیدم و با ارسال آن موافقم.");
    state.previewPre.scrollTop = 0;
    if (typeof dlg.showModal === "function") dlg.showModal();
    else dlg.setAttribute("open", "");
  }

  // ---- chat rendering ------------------------------------------------------
  function setStatus(text, isError) {
    if (!state.status) return;
    state.status.textContent = text;
    state.status.className = "chatStatus" + (isError ? " error" : "");
  }
  function messageNode(msg, index) {
    const isUser = msg.role === "user";
    const hasError = !isUser && Boolean(msg.error);
    const hasContent = Boolean(msg.content && String(msg.content).trim());
    const wrap = el("article", "chatMsg " + (isUser ? "fromUser" : "fromAi") + (hasError ? " isError" : ""));
    const avatar = el("span", "chatAvatar", spark(19));
    avatar.setAttribute("aria-hidden", "true");
    const body = el("div", "chatBubble");
    const meta = el("div", "chatMeta", el("strong", "", isUser ? t("You", "شما") : "VibeLint AI"));
    if (hasError) {
      meta.append(el("span", "chatBadgeError", t("Error", "خطا")));
    }
    const content = el("div", "chatContent");
    content.dir = "auto";
    if (isUser) {
      content.append(el("p", "", msg.content));
    } else if (hasContent) {
      renderMarkdown(content, msg.content);
    } else if (msg.streaming) {
      content.append(el("p", "chatTyping", t("Thinking and reading the selected context…", "در حال فکر کردن و خواندن داده‌های انتخاب‌شده…")));
    }
    if (hasError) {
      const errBox = el("div", "chatErrorBox", el("p", "", msg.errorText || streamErrorText(msg.interrupted ? "incomplete" : "unavailable")));
      content.append(errBox);
    }
    if (msg.streaming) content.setAttribute("aria-busy", "true");
    body.append(meta, content);
    if (!isUser && !msg.streaming) {
      const actions = el("div", "chatMsgActions");
      if (hasContent) {
        const text = msg.content;
        const copyBtn = btn("chatCopySmall", () => copyText(text, copyBtn), t("Copy answer", "کپی پاسخ"));
        actions.append(copyBtn);
      }
      if (hasContent && (msg.interrupted || msg.stopped) && index === state.messages.length - 1) {
        actions.append(btn("chatCopySmall resumeAnswer", () => continueAnswer(msg), t("Continue answer", "ادامهٔ پاسخ")));
      }
      const isLast = index === state.messages.length - 1 || (index === state.messages.length - 2 && state.messages[state.messages.length - 1].stopped);
      if (hasError && index === state.messages.length - 1) {
        const retry = btn("chatCopySmall chatRetryBtn", () => regenerate(), t("Retry", "تلاش دوباره"));
        actions.append(retry);
      } else if (isLast) {
        const regen = btn("chatCopySmall", () => regenerate(), t("Regenerate", "تولید دوباره"));
        actions.append(regen);
      }
      if (actions.childNodes.length) body.append(actions);
    }
    if (!isUser && msg.stopped) body.append(el("p", "chatStoppedNote", t("Stopped. Partial answer kept locally.", "متوقف شد. پاسخ ناقص محلی نگه داشته شد.")));
    if (!isUser) wrap.append(avatar);
    wrap.append(body);
    return wrap;
  }
  function renderThread() {
    if (!state.thread) return;
    const follow = atEnd();
    const previousTop = state.thread.scrollTop;
    state.root.classList.toggle("hasMessages", !!state.messages.length);
    state.thread.replaceChildren();
    if (!state.messages.length) {
      const empty = el("div", "chatEmpty",
        el("strong", "", t("Where should we start?", "از کجا شروع کنیم؟")),
        el("p", "", t("Choose a topic or ask a question about this report.", "یک موضوع انتخاب کنید یا دربارهٔ گزارش بپرسید.")));
      state.thread.append(empty);
    } else {
      state.messages.forEach((m, i) => state.thread.append(messageNode(m, i)));
    }
    state.thread.scrollTop = follow ? state.thread.scrollHeight : previousTop;
    syncJump();
  }
  function atEnd() {
    const node = state.thread;
    return node.scrollHeight - node.clientHeight - node.scrollTop < 50;
  }
  function syncJump() {
    state.jump.hidden = !state.messages.length || atEnd();
  }
  function updateComposerState() {
    if (!state.input || !state.sendBtn) return;
    const hasText = state.input.value.trim().length > 0;
    state.sendBtn.disabled = state.loading || !hasText;
    state.sendBtn.hidden = state.loading;
    state.input.style.height = "auto";
    state.input.style.height = Math.min(180, state.input.scrollHeight + 2) + "px";
    if (state.stopBtn) state.stopBtn.hidden = !state.loading;
    if (state.selectionChip) {
      const n = state.selected.size;
      state.selectionChip.replaceChildren();
      state.selectionChip.hidden = n === 0;
      if (n) {
        state.selectionChip.append(
          el("span", "", t(`${num(n)} finding(s) selected`, `${num(n)} یافته انتخاب شده`)),
          btn("chatChipClear", () => {
            state.selected.clear();
            document.querySelectorAll("input[data-finding-select]").forEach((box) => (box.checked = false));
            updateComposerState();
          }, t("Clear", "پاک کردن")),
        );
      }
    }
  }
  function updateLocaleUi() {
    if (!state.root) return;
    state.root.querySelectorAll("[data-en]").forEach((node) => {
      node.textContent = state.fa ? node.dataset.fa : node.dataset.en;
    });
    state.root.querySelectorAll("[data-en-placeholder]").forEach((node) => {
      node.placeholder = state.fa ? node.dataset.faPlaceholder : node.dataset.enPlaceholder;
    });
    state.root.querySelectorAll("[data-en-label]").forEach((node) => {
      node.setAttribute("aria-label", state.fa ? node.dataset.faLabel : node.dataset.enLabel);
    });
    state.quickButtons.forEach((btnEl, id) => {
      const a = ACTIONS.find((x) => x.id === id);
      if (a) btnEl.setAttribute("aria-pressed", String(state.action === id));
    });
  }

  // ---- sending and streaming ----------------------------------------------
  function userHistoryForPayload(question, replaceLast) {
    const history = state.messages.slice();
    if (replaceLast && history.length && history[history.length - 1].role === "assistant") history.pop();
    history.push({ role: "user", content: question });
    return history;
  }
  function composerQuestion(action) {
    const typed = state.input && state.input.value.trim();
    if (typed) return truncate(typed, MAX_MESSAGE_CHARS);
    const act = ACTIONS.find((a) => a.id === action);
    return act ? t(act.prompt[0], act.prompt[1]) : "";
  }
  function requestSend(action) {
    if (state.loading) return;
    state.action = action;
    state.quickButtons.forEach((b, id) => b.setAttribute("aria-pressed", String(id === action)));
    const typed = state.input ? state.input.value.trim() : "";
    const question = composerQuestion(action);
    if (!question) {
      setStatus(t("Type a question first.", "ابتدا یک سؤال بنویسید."), true);
      state.input && state.input.focus();
      return;
    }
    if (typed.length > MAX_MESSAGE_CHARS) {
      setStatus(t(`Question is longer than ${num(MAX_MESSAGE_CHARS)} characters.`, `سؤال بیش از ${num(MAX_MESSAGE_CHARS)} نویسه است.`), true);
      return;
    }
    const history = userHistoryForPayload(question, false);
    const payload = buildPayload(action, question, history);
    state.pendingQuestion = redact(question);
    openPreview(payload, { regenerate: false, appendUser: true });
  }
  function continueAnswer(msg) {
    if (state.loading || state.messages.at(-1) !== msg) return;
    const question = t(
      "Continue exactly from the end of the previous partial answer. Do not repeat earlier sections. Finish all remaining steps and code.",
      "پاسخ ناتمام قبلی را دقیقاً از محل قطع شدن ادامه بده. قسمت‌های قبلی را تکرار نکن و همهٔ مراحل و کدهای باقی‌مانده را کامل کن."
    );
    // Only this explicit action may include a partial reply in the preview.
    const history = state.messages.slice(0, -1);
    history.push({role: "assistant", content: msg.content}, {role: "user", content: question});
    const payload = buildPayload("custom", question, history, true);
    if (!payload.obj.messages.some(m => m.role === "assistant")) {
      setStatus(t("The previous answer is unavailable. Retry the original question.", "پاسخ قبلی در دسترس نیست. سؤال اصلی را دوباره بفرستید."), true);
      return;
    }
    state.pendingQuestion = question;
    openPreview(payload, { continuation: true });
  }
  function regenerate() {
    if (state.loading) return;
    let history = state.messages.slice();
    while (history.length && history[history.length - 1].role === "assistant") history.pop();
    const lastUser = [...history].reverse().find((m) => m.role === "user");
    if (!lastUser) return;
    const question = lastUser.content;
    if (lastUser.continuation && history.at(-2)?.role === "assistant") {
      history[history.length - 2] = {role:"assistant", content:history.at(-2).content};
    }
    const payload = buildPayload(state.messages.at(-1)?.action || "custom", question, history, lastUser.continuation);
    state.pendingQuestion = redact(question);
    openPreview(payload, { regenerate: true, appendUser: false, question });
  }
  function confirmDialog() {
    if (!state.pending || !state.consent.checked || state.loading) return;
    const payload = state.pending;
    const dlg = state.dialog;
    const appendUser = !payload.regenerate;
    if (appendUser) {
      state.messages.push({ role: "user", continuation:payload.continuation, content: state.pendingQuestion || "" });
    } else if (state.messages.length && state.messages[state.messages.length - 1].role === "assistant") {
      state.messages.pop();
    }
    const assistant = { role: "assistant", action: payload.action, content: "", streaming: true, error: false, stopped: false };
    state.messages.push(assistant);
    savePersisted();
    if (state.input && !payload.continuation && !payload.regenerate) {
      state.input.value = "";
      state.action = "custom";
      state.quickButtons.forEach(b => b.setAttribute("aria-pressed", "false"));
    }
    updateComposerState();
    state.confirming = true;
    if (dlg.open) dlg.close();
    else dlg.removeAttribute("open");
    startStreaming(payload, assistant);
  }
  function setLoading(loading) {
    state.loading = loading;
    updateComposerState();
    if (state.root) state.root.classList.toggle("isLoading", loading);
  }
  function streamErrorText(code) {
    if (code === "capacity") return t("The AI service is rate limited. Try later.", "سرویس هوش مصنوعی به سقف درخواست‌ها رسیده است. کمی بعد دوباره امتحان کنید.");
    if (code === "billing") return t("The AI service needs additional credit. Contact the maintainer.", "اعتبار سرویس کافی نیست. مدیر پروژه باید اعتبار سرویس را بررسی کند.");
    if (["authorization","configuration","unsupported"].includes(code)) return t("The maintainer needs to check the AI service configuration.", "مدیر پروژه باید تنظیمات سرویس هوش مصنوعی را بررسی کند.");
    if (code === "network") return t("Connection failed. Check your network and retry.", "ارتباط با سرویس برقرار نشد. اینترنت را بررسی کنید و دوباره تلاش کنید.");
    if (code === "limit") return t("AI request limit reached. Try again later. Your local report is unchanged.", "سهمیه یا محدودیت درخواست هوش مصنوعی پر شده است. بعداً دوباره امتحان کنید. گزارش محلی شما تغییری نکرد.");
    if (code === "origin") return t("This page origin is not allowed by the AI gateway. Open the saved HTML report directly or from the official VibeLint site.", "مبدأ این صفحه توسط دروازهٔ هوش مصنوعی مجاز نیست. فایل گزارش HTML را مستقیماً یا از سایت رسمی VibeLint باز کنید.");
    if (code === "invalid") return t("The AI gateway rejected this request. Try a shorter question or less context.", "دروازهٔ هوش مصنوعی این درخواست را نپذیرفت. سؤال کوتاه‌تر یا دادهٔ کمتری امتحان کنید.");
    if (code === "length") return t("The model reached its response limit.", "مدل به سقف پاسخ این درخواست رسید.");
    if (code === "incomplete") return t("Incomplete reply. The connection ended before completion was confirmed.", "ارتباط پیش از تأیید پایان پاسخ قطع شد.");
    if (code === "cancelled") return t("Response stopped. The partial answer stays in this conversation.", "پاسخ متوقف شد. بخش ناقص در همین گفتگو می‌ماند.");
    if (code === "empty") return t("VibeLint AI returned an empty response. Try again.", "VibeLint AI پاسخ خالی برگرداند. دوباره تلاش کنید.");
    return t("VibeLint AI is unavailable right now. Your local report is unchanged.", "سرویس VibeLint AI در حال حاضر در دسترس نیست. گزارش محلی شما تغییری نکرد.");
  }

  function chatFailure(code) {
    return Object.assign(new Error(code), { code });
  }

  function parseChatEvent(line) {
    if (!line.startsWith("data:")) return null;
    const raw = line.slice(5).trim();
    if (!raw) return null;
    let event;
    try {
      event = JSON.parse(raw);
    } catch {
      throw chatFailure("incomplete");
    }
    if (event?.error) throw chatFailure(event.reason === "length" ? "length" : String(event.error));
    if (typeof event?.delta !== "string" && event?.done !== true) throw chatFailure("incomplete");
    return event;
  }

  async function readChatEvents(body, appendDelta) {
    const reader = body.getReader();
    const decoder = new TextDecoder();
    let pending = "";
    try {
      for (;;) {
        const { value, done } = await reader.read();
        const lines = (pending + decoder.decode(value, { stream: !done })).split("\n");
        pending = done ? "" : lines.pop();
        for (const line of lines) {
          const event = parseChatEvent(line.trim());
          if (!event) continue;
          if (typeof event.delta === "string") appendDelta(event.delta);
          if (event.done === true) {
            if (typeof event.text !== "string" || !event.text.trim()) throw chatFailure("incomplete");
            return event.text;
          }
        }
        if (done) throw chatFailure("incomplete");
      }
    } finally {
      reader.cancel().catch(() => {});
    }
  }

  async function requestAnswer(payload, controller, appendDelta) {
    const res = await fetch(AI_URL, {
        method: "POST",
        headers: { "Content-Type": "application/json" },
        body: payload.json,
        credentials: "omit",
        redirect: "error",
        referrerPolicy: "no-referrer",
        signal: controller.signal,
      });
      if (!res.ok) {
        const reason = res.status === 503 ? (await res.json().catch(()=>null))?.error : "";
        const known = ["capacity","billing","authorization","configuration","unsupported"].includes(reason);
        const code = known ? reason : ({429:"limit",403:"origin",400:"invalid",502:"incomplete"})[res.status] || "unavailable";
        throw chatFailure(code);
      }
    if (/text\/event-stream/i.test(res.headers.get("content-type")) && res.body?.getReader) {
      return readChatEvents(res.body, appendDelta);
    }
    const json = await res.json().catch(() => null);
    if (typeof json?.text !== "string" || !json.text.trim()) throw chatFailure("empty");
    return json.text;
  }

  function streamRenderer(assistant) {
    let queued = false;
    let displayed = 0;
    let liveText;
    function paint() {
      queued = false;
      if (!assistant.streaming || state.messages.at(-1) !== assistant) return;
      const node = state.thread.querySelector(".fromAi:last-child .chatContent");
      if (!node) return;
      const follow = atEnd();
      if (liveText?.parentNode !== node) {
        liveText = document.createTextNode("");
        node.replaceChildren(liveText);
        displayed = 0;
      }
      liveText.appendData(assistant.content.slice(displayed));
      displayed = assistant.content.length;
      if (follow) state.thread.scrollTop = state.thread.scrollHeight;
      syncJump();
    }
    return delta => {
      assistant.content += delta;
      if (!queued) {
        queued = true;
        requestAnimationFrame(paint);
      }
    };
  }

  function failureCode(err, partial) {
    if (err?.name === "AbortError") return "cancelled";
    if (err?.code === "length") return "length";
    if (partial && (!err?.code || err.code === "incomplete")) return "incomplete";
    if (err instanceof TypeError) return "network";
    return err?.code || "unavailable";
  }

  async function startStreaming(payload, assistant) {
    setLoading(true);
    setStatus(t("Sending the confirmed payload…", "در حال ارسال دادهٔ تأییدشده…"), false);
    const controller = new AbortController();
    state.controller = controller;
    state.lastPayload = payload;
    const appendDelta = streamRenderer(assistant);
    renderThread();
    state.thread.scrollTop = state.thread.scrollHeight;
    try {
      const answer = await requestAnswer(payload, controller, appendDelta);
      if (state.controller !== controller) return;
      assistant.content = answer.trim();
      assistant.streaming = false;
      assistant.error = false;
      savePersisted();
      renderThread();
      setStatus(t("Answer received", "پاسخ دریافت شد"), false);
    } catch (err) {
      if (state.controller !== controller) return;
      const code = failureCode(err, assistant.content);
      assistant.interrupted = code === "length" || code === "incomplete";
      const aborted = code === "cancelled";
      assistant.streaming = false;
      assistant.stopped = aborted;
      assistant.error = code !== "cancelled";
      assistant.errorText = code !== "cancelled" ? streamErrorText(code) : "";
      assistant.content = (assistant.content || "").trim();
      if (!assistant.content && code !== "cancelled") assistant.content = "";
      savePersisted();
      renderThread();
      setStatus(streamErrorText(code), code !== "cancelled");
    } finally {
      if (state.controller === controller) {
        state.controller = null;
        setLoading(false);
      }
    }
  }
  function stopStreaming() {
    if (state.controller) {
      try {
        state.controller.abort();
      } catch {
        // Ignore.
      }
    }
  }

  // ---- main panel construction ---------------------------------------------
  function buildPanel() {
    state.fa = isFa();
    const panel = el("section", "panel chatPanel");
    panel.id = "vibelint-chat";
    panel.setAttribute("aria-labelledby", "chat-title");
    const head = el("div", "chatHead");
    const brandWrap = el("div", "chatBrand");
    const brandMark = el("div", "chatMark", spark(24));
    const titleWrap = el("div", "chatTitleWrap");
    const titleRow = el("div", "chatTitleRow");
    const h2 = el("h2", "");
    h2.id = "chat-title";
    const brandName = el("bdi", "chatBrandName", "VibeLint AI");
    brandName.dir = "ltr";
    h2.append(brandName);
    const pill = el("span", "chatPrivacyPill", svg("M12 3l7 4v5c0 4.5-3 7.5-7 9-4-1.5-7-4.5-7-9V7z", 12), t("Consent-first", "تأیید پیش از ارسال"));
    titleRow.append(h2, pill);
    titleWrap.append(titleRow);
    brandWrap.append(brandMark, titleWrap);
    const newChat = btn("chatSecondary chatNewBtn", () => clearConversation(), svg("M12 5v14M5 12h14", 17), el("span", "", t("New chat", "گفتگوی تازه")));
    newChat.dataset.en = "New chat";
    newChat.dataset.fa = "گفتگوی تازه";
    head.append(brandWrap, newChat);
    panel.append(head);

    // Quick actions
    const quick = el("div", "quickActions");
    quick.setAttribute("role", "group");
    quick.setAttribute("aria-label", t("Quick actions", "کارهای سریع"));
    ACTIONS.forEach((a) => {
      const iconBox = el("span", "topicMark", svg(a.icon, 20));
      const b = btn("quickAction", () => {
        state.action = a.id;
        state.quickButtons.forEach((x, id) => x.setAttribute("aria-pressed", String(id === a.id)));
        if (!state.input.value.trim() || ACTIONS.some(x => x.prompt.includes(state.input.value.trim()))) state.input.value = t(a.prompt[0], a.prompt[1]);
        updateComposerState();
        state.input.focus();
      }, iconBox);
      b.dataset.action = a.id;
      b.setAttribute("aria-pressed", String(state.action === a.id));
      const text = el("span", "quickText");
      const title = el("strong", "", t(a.title[0], a.title[1]));
      const hint = el("span", "", t(a.hint[0], a.hint[1]));
      text.append(title, hint);
      b.append(text);
      b.title = t(a.hint[0], a.hint[1]);
      state.quickButtons.set(a.id, b);
      quick.append(b);
    });


    // Thread
    const thread = el("div", "chatThread");
    thread.setAttribute("role", "log");
    thread.setAttribute("aria-live", "polite");
    thread.setAttribute("aria-label", t("Conversation", "گفتگو"));
    state.thread = thread;
    state.jump = btn("chatJump", () => {
      thread.scrollTop = thread.scrollHeight;
      syncJump();
    }, svg("M12 4v16m-6-6 6 6 6-6", 16), t("Latest", "آخرین پیام"));
    thread.onscroll = syncJump;
    panel.append(thread, state.jump, quick);

    // Composer
    const input = el("textarea", "chatInput");
    input.id = "chat-input";
    input.rows = 1;
    input.dir = "auto";
    input.value = state.input?.value || "";
    input.maxLength = MAX_MESSAGE_CHARS;
    input.placeholder = t("Ask about this project…", "سؤال خود را دربارهٔ این پروژه بنویسید…");
    input.dataset.enPlaceholder = "Ask about this project…";
    input.dataset.faPlaceholder = "سؤال خود را دربارهٔ این پروژه بنویسید…";
    input.setAttribute("aria-label", t("Ask VibeLint AI a question", "سؤال خود را از VibeLint AI بپرسید"));
    input.oninput = () => {
      if (!input.value.trim()) {
        state.action = "custom";
        state.quickButtons.forEach(b => b.setAttribute("aria-pressed", "false"));
      }
      updateComposerState();
    };
    input.onkeydown = (e) => {
      if (e.key === "Enter" && !e.shiftKey && !e.isComposing) {
        e.preventDefault();
        requestSend(state.action);
      }
    };
    state.input = input;
    state.sendBtn = btn("chatPrimary chatSend", () => requestSend(state.action), svg("M5 12h14M13 6l6 6-6 6", 16), el("span", "", t("Preview", "پیش‌نمایش")));
    state.sendBtn.id = "chat-send";
    state.stopBtn = btn("chatSecondary chatStop", () => stopStreaming(), el("span", "", t("Stop", "توقف")));
    state.stopBtn.hidden = true;
    state.selectionChip = el("div", "chatSelectionChip");
    state.selectionChip.hidden = true;
    const composerHintInline = el("span", "chatComposerHint",
      el("kbd", "", "Enter"), " ", t("preview", "پیش‌نمایش"),
      " · ",
      el("kbd", "", "Shift+Enter"), " ", t("new line", "خط جدید"),
    );
    const composerBar = el("div", "chatComposerBar", composerHintInline, el("div", "chatComposerBtns", state.stopBtn, state.sendBtn));
    const composerBox = el("div", "chatComposerBox", input, composerBar);
    const composer = el("form", "chatComposer");
    composer.onsubmit = (e) => {
      e.preventDefault();
      requestSend(state.action);
    };
    composer.append(state.selectionChip, composerBox);
    panel.append(composer);

    // Advanced settings
    const adv = el("details", "chatAdvanced");
    const advSummary = el("summary", "", t("Context & privacy", "داده‌ها و حریم خصوصی"));
    const advBody = el("div", "chatAdvancedBody");
    const field = (label, control) => {
      const lab = el("label", "chatField", el("span", "", label), control);
      return lab;
    };
    const projectSel = el("select");
    projectSel.id = "ai-scope-project";
    projectSel.setAttribute("aria-label", t("AI project scope", "محدودهٔ پروژه برای AI"));
    projectSel.add(new Option(t("All projects", "همهٔ پروژه‌ها"), ""));
    for (const p of projects) {
      const root = p.root || ".";
      projectSel.add(new Option(p.name || root, root));
    }
    projectSel.onchange = () => {
      state.project = projectSel.value;
    };
    const langSel = el("select");
    langSel.id = "ai-scope-language";
    langSel.setAttribute("aria-label", t("AI language scope", "محدودهٔ زبان برای AI"));
    langSel.add(new Option(t("All languages", "همهٔ زبان‌ها"), ""));
    const langs = [...new Set(findings.map((f) => languageFor(f.location && f.location.path)))].sort();
    for (const l of langs) langSel.add(new Option(l, l));
    langSel.onchange = () => {
      state.language = langSel.value;
    };
    const modInput = el("input");
    modInput.id = "ai-scope-module";
    modInput.type = "text";
    modInput.dir = "ltr";
    modInput.placeholder = "src/feature";
    modInput.oninput = () => {
      state.module = modInput.value.trim();
    };
    const maxSel = el("select");
    for (const n of [4, 8, 12]) maxSel.add(new Option(String(n), String(n), false, n === state.maxFindings));
    maxSel.onchange = () => {
      state.maxFindings = Number(maxSel.value) || 8;
    };
    const snippetToggle = el("input");
    snippetToggle.type = "checkbox";
    snippetToggle.checked = state.includeSnippets;
    snippetToggle.onchange = () => {
      state.includeSnippets = snippetToggle.checked;
    };
    const snippetLabel = el("label", "chatCheck", snippetToggle, el("span", "", t("Include redacted code excerpts from this report when available", "در صورت وجود، قطعه‌کدهای پاک‌سازی‌شدهٔ گزارش را بفرست")));
    const persistToggle = el("input");
    persistToggle.type = "checkbox";
    persistToggle.checked = state.persist;
    persistToggle.onchange = () => {
      state.persist = persistToggle.checked;
      if (!storageSet(STORE_PERSIST, state.persist ? "1" : "0") && state.persist) {
        state.persist = false;
        persistToggle.checked = false;
        setStatus(t("Local storage is unavailable here, so chat history cannot be saved.", "ذخیره‌سازی محلی در اینجا در دسترس نیست، پس تاریخچه ذخیره نمی‌شود."), true);
        return;
      }
      if (state.persist) savePersisted();
      else storageSet(chatKey, null);
    };
    const persistLabel = el("label", "chatCheck", persistToggle, el("span", "", t("Save conversation history on this device only", "ذخیرهٔ تاریخچهٔ گفتگو فقط روی همین دستگاه")));
    const exportBtn = btn("chatSecondary", () => {
      const blob = new Blob([JSON.stringify({ report: reportKey(), messages: state.messages }, null, 2)], { type: "application/json" });
      const a = document.createElement("a");
      a.href = URL.createObjectURL(blob);
      a.download = "vibelint-chat.json";
      a.click();
      setTimeout(() => URL.revokeObjectURL(a.href), 1500);
    }, t("Export conversation JSON", "خروجی JSON گفتگو"));
    advBody.append(
      el("p", "muted", t(
        "Choose which findings and excerpts to include. You can review the exact request before sending.",
        "محدودهٔ یافته‌ها و قطعه‌کدها را انتخاب کنید. پیش از ارسال می‌توانید متن کامل درخواست را ببینید.",
      )),
      el("div", "chatAdvancedGrid",
        field(t("Project scope", "محدودهٔ پروژه"), projectSel),
        field(t("Language scope", "محدودهٔ زبان"), langSel),
        field(t("Module prefix", "پیشوند ماژول"), modInput),
        field(t("Maximum findings", "حداکثر یافته"), maxSel),
      ),
      snippetLabel,
      persistLabel,
      el("div", "chatAdvancedActions", exportBtn),
    );
    projectSel.value = state.project;
    langSel.value = state.language;
    modInput.value = state.module;
    adv.append(advSummary, advBody);
    panel.append(adv);

    const status = el("p", "chatStatus");
    status.id = "chat-status";
    status.setAttribute("role", "status");
    status.setAttribute("aria-live", "polite");
    status.textContent = state.loading ? t("Receiving…", "در حال دریافت…") : "";
    state.status = status;
    panel.append(status);
    state.root = panel;
    state.quickButtons.forEach((b, id) => b.setAttribute("aria-pressed", String(id === state.action)));
    updateComposerState();
    renderThread();
    return panel;
  }

  function clearConversation() {
    if (state.loading) stopStreaming();
    state.controller = null;
    state.action = "custom";
    state.quickButtons.forEach(b => b.setAttribute("aria-pressed", "false"));
    state.input.value = "";
    setLoading(false);
    state.messages = [];
    state.lastPayload = null;
    storageSet(chatKey, null);
    if (state.status) setStatus(t("Conversation cleared.", "گفتگو پاک شد."), false);
    renderThread();
  }

  function mount() {
    const app = document.getElementById("app");
    if (!app) return;
    // Remove legacy level-menu panel; the new chat replaces it.
    app.querySelectorAll(".aiPanel").forEach((node) => node.remove());
    // Remove old chat mounted on a previous render, keep the conversation.
    const old = document.getElementById("vibelint-chat");
    if (old) old.remove();
    if (state.dialog && !state.dialog.open) state.dialog.remove();
    const shouldBuild = !state.root || !state.root.isConnected;
    const panel = shouldBuild ? buildPanel() : state.root;
    const faNow = isFa();
    if (faNow !== state.fa && state.root) {
      state.fa = faNow;
      updateLocaleUi();
    }
    const main = app.querySelector("main");
    if (!main) return;
    const findingsPanel = document.getElementById("findings");
    const studio = document.getElementById("studio");
    if (findingsPanel && findingsPanel.parentNode === main) main.insertBefore(panel, findingsPanel);
    else if (studio && studio.parentNode === main) main.insertBefore(panel, studio);
    else main.append(panel);
    syncJump();
    // Keep nav link pointing at the new chat anchor.
    const nav = document.querySelector("nav.jump");
    if (nav && !nav.querySelector('[data-target="vibelint-chat"]')) {
      const link = btn("navlink", () => document.getElementById("vibelint-chat")?.scrollIntoView({ block: "start" }), typeof window.vlIcon3d === "function" ? window.vlIcon3d("chat", 20) : spark(20), t("AI chat", "چت AI"));
      link.dataset.target = "vibelint-chat";
      nav.append(link);
    }
  }

  document.addEventListener("vibelint:selection", (event) => {
    const ids = Array.isArray(event.detail) ? event.detail : [];
    state.selected = new Set(ids);
    updateComposerState();
  });
  document.addEventListener("vibelint:open-ai", (event) => {
    const { id, goal } = event.detail || {};
    if (id) {
      state.selected.add(id);
      const box = document.querySelector(`input[data-finding-select="${CSS.escape(id)}"]`);
      if (box) box.checked = true;
    }
    state.action = goal === "fix" ? "fix" : goal === "prompt" ? "prompt" : "smart";
    mount();
    if (state.input) {
      state.input.value = goal === "fix"
        ? t("Suggest a safe fix for the selected finding with a short code example and verification step.", "برای یافتهٔ انتخاب‌شده یک اصلاح ایمن همراه با نمونه کد کوتاه و روش تأیید پیشنهاد بده.")
        : goal === "prompt"
          ? t("Write a ready-to-paste prompt for an AI coding agent to investigate and fix the selected finding.", "یک پرامپت آماده برای ایجنت برنامه‌نویسی بنویس تا یافتهٔ انتخاب‌شده را بررسی و اصلاح کند.")
          : t("Explain the selected finding: is it likely real, how can I verify it, and what should I do next?", "یافتهٔ انتخاب‌شده را توضیح بده: چقدر احتمال دارد واقعی باشد، چطور تأییدش کنم و قدم بعدی چیست؟");
    }
    updateComposerState();
    document.getElementById("vibelint-chat")?.scrollIntoView({ block: "start" });
    if (state.input) state.input.focus();
  });

  loadPersisted();
  state.fa = isFa();
  mount();
  // Re-mount after dashboard locale/filter re-renders replace #app content.
  let pending = false;
  const observer = new MutationObserver(() => {
    const old = document.querySelector(".aiPanel");
    const chat = document.getElementById("vibelint-chat");
    if (old || !chat) {
      if (pending) return;
      pending = true;
      requestAnimationFrame(() => {
        pending = false;
        state.quickButtons.clear();
        state.root = chat && chat.isConnected ? chat : null;
        mount();
      });
    }
  });
  const app = document.getElementById("app");
  if (app) observer.observe(app, { childList: true, subtree: false });
})();
