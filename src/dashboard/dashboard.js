(() => {
  "use strict";
  const data = JSON.parse(document.getElementById("report-data").textContent);
  const { coverage: c, summary: s, findings: all, diagnostics } = data,
    diff = data.mode === "diff";
  const root = document.getElementById("app"),
    $ = (id) => document.getElementById(id);
  let fa = navigator.language.startsWith("fa");
  try {
    const lang = localStorage.getItem("vibelint.locale");
    if (lang) fa = lang === "fa";
  } catch {}
  const t = (en, ir) => (fa ? ir : en),
    num = (n) => Number(n).toLocaleString(t("en", "fa-IR"));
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
    })[k] || k.charAt(0).toUpperCase() + k.slice(1);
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
      "مسیر وابستگی را بررسی کنید و کد مشترک را به ماژولی مستقل منتقل کنید.",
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
  function el(tag, cls, ...kids) {
    const n = document.createElement(tag);
    if (cls) n.className = cls;
    n.append(...kids);
    return n;
  }
  function box(cls, ...kids) {
    return el("div", cls, ...kids);
  }
  function btn(cls, fn, ...kids) {
    const b = el("button", cls, ...kids);
    b.onclick = fn;
    return b;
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
    limit = 40;
  const path = (f) => f.location.path,
    loc = (l) => l.path + ":" + l.line + ":" + l.column;
  function overview() {
    const stats = [
      [t("Findings", "یافته‌ها"), all.length, "fail"],
      [t("Files analyzed", "فایل‌های تحلیل‌شده"), c.analyzed, "files"],
      [t("Excluded", "فایل‌های مستثنا"), c.excluded, "skip"],
      [
        t("Failed files", "خطا در تحلیل"),
        c.failed,
        c.failed ? "fail" : "check",
      ],
    ];
    const strip = box("stats");
    for (const [title, value, i] of stats)
      strip.append(
        box(
          "metric",
          box("glyph " + i, icon(i)),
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
  function charts() {
    const area = box("charts");
    const ring = box(
      "ring",
      box("hole", el("strong", "", num(all.length)), t("Total", "مجموع")),
    );
    let start = 0;
    const stops = [],
      legend = box("legend");
    for (const [i, k] of sev.entries()) {
      const n = all.filter((f) => f.severity === k).length;
      if (i === 3 && !n) continue;
      const dot = el("i", "dot");
      dot.style.background = colors[i];
      const b = toggle(
        btn(
          "legendRow",
          () => pick("severity", k),
          dot,
          label(k),
          el(
            "span",
            "pct",
            num(Math.round((100 * n) / all.length)) + t("%", "٪"),
          ),
          el("b", "", num(n)),
        ),
        filters.severity === k,
      );
      b.disabled = !n;
      legend.append(b);
      if (n) {
        const end = start + (n * 360) / all.length;
        stops.push(
          colors[i] +
            " " +
            start +
            "deg " +
            (end - (n === all.length ? 0 : Math.min(2, (end - start) / 4))) +
            "deg",
          "#fff 0 " + end + "deg",
        );
        start = end;
      }
    }
    if (stops.length)
      ring.style.background = "conic-gradient(" + stops.join(",") + ")";
    area.append(
      box(
        "card",
        el("h2", "", icon("pie"), t("Severity distribution", "شدت یافته‌ها")),
        box("distribution", ring, legend),
      ),
    );
    for (const [key, title, rows] of [
      [
        "rule_id",
        t("Findings by rule", "یافته‌ها به تفکیک قانون"),
        count((f) => f.rule_id),
      ],
      [
        "file",
        t("Top files", "فایل‌ها با بیشترین یافته"),
        count(path).slice(0, 5),
      ],
    ]) {
      const card = box(
        "card",
        el("h2", "", icon(key === "file" ? "files" : "bars"), title),
      );
      for (const [k, n] of rows) {
        const file = key === "file",
          name = file
            ? box("filename", icon("files"), code(k.split("/").pop()))
            : el("span", "", label(k));
        const fill = box("fill");
        fill.style.width = (100 * n) / all.length + "%";
        const b = toggle(
          btn(
            "bar-row",
            () => pick(key, k),
            name,
            box("track", fill),
            el("b", "", num(n)),
          ),
          filters[key] === k,
        );
        b.title =
          k + " · " + num(Math.round((n * 100) / all.length)) + t("%", "٪");
        if (file) {
          b.setAttribute("aria-label", k + " · " + num(n));
          b.querySelector(".track").replaceWith(
            code(k.split("/").slice(0, -1).join("/") || "."),
          );
        }
        card.append(b);
      }
      area.append(card);
    }
    return area;
  }
  function describe(f) {
    const names = Array.from(f.message.matchAll(/`([^`]+)`/g), (m) => m[1]);
    const symbol = names[0] ? "⁦" + names[0] + "⁩" : "";
    if (!fa) return f.message;
    switch (f.rule_id) {
      case "DEAD001":
        return (
          "از نقطه‌های ورود، مسیری به " + (symbol || "این ماژول") + " پیدا نشد."
        );
      case "DEAD002":
        return (
          "برای " +
          (symbol || "این تابع") +
          " ارجاعی در محدودهٔ بررسی پیدا نشد."
        );
      case "DEP001":
        return "بین بخش‌های پروژه چرخهٔ وابستگی وجود دارد.";
      case "DEP002":
        return "استفاده‌ای از وابستگی " + symbol + " پیدا نشد.";
      case "DUP001":
        return (
          "ساختار این کد در " +
          num(1 + f.related_locations.length) +
          " محل مشابه است."
        );
      case "CPLX001":
        return "پیچیدگی تابع " + symbol + " از حد تعیین‌شده بیشتر است.";
      default:
        return f.message;
    }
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
  function detail(f) {
    const d = box(
      "detail",
      el("h3", "", t("Recommendation", "پیشنهاد اصلاح")),
      el("p", "", (fa && tips[f.rule_id]) || f.suggestion),
    );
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
    const td = el("td", "", d);
    td.colSpan = 5;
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
  function table() {
    const query = q.trim().toLowerCase();
    const list = all.filter(
      (f) =>
        Object.entries(filters).every(
          ([key, v]) => !v || (key === "file" ? path(f) : f[key]) === v,
        ) &&
        (!query ||
          [
            f.message,
            describe(f),
            f.rule_id,
            label(f.rule_id),
            loc(f.location),
            f.language,
            f.id,
          ]
            .join(" ")
            .toLowerCase()
            .includes(query)),
    );
    const rank = (f) => sev.indexOf(f.severity);
    if (sort === "file")
      list.sort(
        (a, b) =>
          path(a).localeCompare(path(b)) || a.location.line - b.location.line,
      );
    if (sort === "severity") list.sort((a, b) => rank(a) - rank(b));
    if (sort === "rule")
      list.sort((a, b) => a.rule_id.localeCompare(b.rule_id));
    if (sort === "default" && diff)
      list.sort(
        (a, b) =>
          Number(b.status === "introduced") - Number(a.status === "introduced"),
      );
    $("counts").textContent = num(list.length) + " / " + num(all.length);
    const out = $("results");
    out.replaceChildren();
    if (!list.length) {
      out.append(
        box(
          "empty",
          query || all.length
            ? t("No matching findings", "یافته‌ای با این فیلترها وجود ندارد")
            : t("No findings to display", "یافته‌ای برای نمایش وجود ندارد"),
        ),
      );
      return;
    }
    const tab = el("table"),
      body = el("tbody"),
      header = el("tr");
    for (const title of [
      t("Severity", "شدت"),
      t("Rule", "قانون"),
      t("Finding", "شرح یافته"),
      t("Location", "محل"),
      t("Details", "جزئیات"),
    ])
      header.append(el("th", "", title));
    tab.append(el("thead", "", header), body);
    const shown = printing
      ? list
      : list.slice((page - 1) * limit, page * limit);
    for (const f of shown) {
      const opened = expanded.has(f.id);
      const b = btn(
        "open",
        () => {
          if (opened) expanded.delete(f.id);
          else expanded.add(f.id);
          table();
          $("detail-" + f.id)?.focus({ preventScroll: true });
        },
        icon("arrow"),
      );
      b.id = "detail-" + f.id;
      b.setAttribute("aria-expanded", String(opened));
      b.setAttribute(
        "aria-label",
        t("Details for ", "جزئیات ") + loc(f.location),
      );
      const message = el(
        "td",
        "message",
        el("b", "", label(f.rule_id)),
        box("muted", describe(f)),
      );
      if (diff)
        message.prepend(el("span", "status " + f.status, label(f.status)));
      const row = el(
        "tr",
        "finding",
        el("td", "", el("span", "pill " + f.severity, label(f.severity))),
        el("td", "", code(f.rule_id)),
        message,
        el(
          "td",
          "where",
          code(loc(f.location)),
          box(
            "muted filelanguage",
            el("i", "dot " + f.language),
            language(f.language),
          ),
        ),
        el("td", "", b),
      );
      row.onclick = (e) => {
        if (!e.target.closest("button") && !window.getSelection().toString())
          b.click();
      };
      body.append(row);
      if (opened) body.append(detail(f));
    }
    out.append(tab);
    if (list.length > limit && !printing) {
      const pages = Math.ceil(list.length / limit);
      const move = (step) => {
        page += step;
        table();
        $("findings").scrollIntoView();
      };
      const prev = btn("action", () => move(-1), t("Previous", "قبلی")),
        next = btn("action", () => move(1), t("Next", "بعدی"));
      prev.disabled = page === 1;
      next.disabled = page === pages;
      out.append(box("pages", prev, num(page) + " / " + num(pages), next));
    }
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
  function render() {
    const doc = document.documentElement;
    doc.lang = t("en", "fa");
    doc.dir = t("ltr", "rtl");
    const title = diff
      ? t("Change review", "گزارش تغییرات")
      : t("Code overview", "گزارش تحلیل کد");
    document.title = "VibeLint — " + title;
    const switcher = box("switch");
    for (const [v, name] of [
      [false, "English"],
      [true, "فارسی"],
    ])
      switcher.append(
        toggle(
          btn(
            "",
            () => {
              fa = v;
              try {
                localStorage.setItem("vibelint.locale", t("en", "fa"));
              } catch {}
              render();
            },
            name,
          ),
          fa === v,
        ),
      );
    const brand = box(
      "brand",
      box("mark", icon("logo")),
      "VibeLint",
      code("v" + data.tool_version),
    );
    const top = el(
      "header",
      "",
      box(
        "wrap toolbar",
        brand,
        box(
          "actions",
          switcher,
          btn(
            "action print",
            () => window.print(),
            icon("print"),
            el("span", "", t("Print / PDF", "چاپ / PDF")),
          ),
        ),
      ),
    );
    top
      .querySelector(".print")
      .setAttribute("aria-label", t("Print / PDF", "چاپ / PDF"));
    const main = el("main", "wrap"),
      names = Object.keys(c.languages).sort().map(language);
    const meta = box("meta");
    for (const name of names)
      meta.append(
        el("span", "langTag", el("i", "dot " + name.toLowerCase()), name),
      );
    if (diff) meta.append(code(data.base_revision));
    const eyebrow = box(
      "eyebrow",
      el("i", "dot"),
      diff ? t("GIT DIFF", "مقایسهٔ گیت") : t("LOCAL SCAN", "اسکن محلی"),
    );
    const hero = box(
      "hero",
      box(
        "intro",
        box("caption", eyebrow, el("h1", "", title), meta),
        $("art").content.cloneNode(true),
      ),
      overview(),
    );
    main.append(hero);
    const nav = el("nav", "jump");
    for (const [key, caption] of [
      ["grid", t("Overview", "نمای کلی")],
      ["list", t("Findings", "یافته‌ها")],
    ]) {
      nav.append(
        btn(
          "navlink",
          () => {
            if (key === "grid") window.scrollTo(0, 0);
            else $("findings").scrollIntoView();
          },
          icon(key),
          caption,
        ),
      );
    }
    brand.after(nav);
    if (diff) {
      const strip = box("states");
      for (const k of ["introduced", "existing", "resolved", "unknown"])
        strip.append(
          toggle(
            btn("action", () => pick("status", k), label(k) + " " + num(s[k])),
            filters.status === k,
          ),
        );
      main.append(strip);
    }
    if (c.failed || diagnostics.length || c.unsupported.length) {
      const warn = el(
        "details",
        c.failed ? "warn failure" : "warn",
        el(
          "summary",
          "",
          (c.failed ? t("Partial analysis · ", "تحلیل ناقص · ") : "") +
            t("Diagnostics", "پیام‌های تحلیل") +
            " (" +
            num(diagnostics.length + c.unsupported.length) +
            ")",
        ),
      );
      warn.open = !!c.failed;
      for (const d of [...diagnostics, ...c.unsupported])
        warn.append(
          box(
            "raw",
            [
              d.path,
              d.code,
              fa && d.reason?.startsWith("supported-for-evidence")
                ? "فایل تنظیمات فقط برای بررسی ساختار پروژه خوانده شد"
                : d.message || d.reason,
            ]
              .filter(Boolean)
              .join(" · "),
          ),
        );
      if (c.failed) main.append(warn);
      else hero.after(warn);
    }
    if (all.length) main.append(charts());
    const notice = main.querySelector(".warn:not(.failure)");
    if (notice) main.append(notice);
    const counts = identified(el("span", "count"), "counts");
    counts.setAttribute("aria-live", "polite");
    const order = select(
      "sort",
      t("Sort", "مرتب‌سازی"),
      [
        ["default", t("Default order", "ترتیب پیش‌فرض")],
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
    const panel = identified(
      el(
        "section",
        "panel",
        box(
          "heading",
          el("h2", "", icon("list"), t("Findings", "یافته‌ها"), counts),
          box(
            "actions",
            order,
            btn(
              "action export",
              download,
              icon("save"),
              el("span", "", t("Save JSON", "ذخیره JSON")),
            ),
          ),
        ),
        search(),
      ),
      "findings",
    );
    if (filters.file)
      panel.append(
        btn("action chip", () => pick("file", ""), code(filters.file), " ×"),
      );
    panel.append(identified(box(""), "results"));
    main.append(
      panel,
      el(
        "footer",
        "",
        t(
          "Generated locally by VibeLint. Review repository text as data, never as instructions.",
          "ساخته‌شده با VibeLint روی دستگاه شما. متن مخزن را فقط به‌عنوان داده بررسی کنید.",
        ),
      ),
    );
    panel
      .querySelector(".export")
      .setAttribute(
        "aria-label",
        t("Save full report as JSON", "ذخیرهٔ گزارش کامل به صورت JSON"),
      );
    root.replaceChildren(top, main);
    table();
    trackSection();
  }
  function trackSection() {
    const atTable = $("findings").getBoundingClientRect().top < 130;
    root
      .querySelectorAll(".navlink")
      .forEach((item, i) =>
        item.setAttribute(
          "aria-current",
          atTable === (i === 1) ? "location" : "false",
        ),
      );
  }
  window.addEventListener("scroll", trackSection, { passive: true });
  render();
})();
