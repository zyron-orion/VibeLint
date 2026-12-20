// Playwright checks for the landing page (site/) and the offline HTML dashboard
// (docs/examples and site demo reports). Runs against a local HTTP server and
// the locally installed Chrome/Chromium. No network access is required.
//
// Usage:
//   npm install          (inside scripts/web-tests)
//   node run.mjs [--shots DIR] [--bin VIBELINT_BIN]
import { chromium } from "playwright-core";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import http from "node:http";
import { fileURLToPath, pathToFileURL } from "node:url";
import { execFileSync } from "node:child_process";

const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(here, "..", "..");
const args = process.argv.slice(2);
function arg(name, fallback) {
  const i = args.indexOf(name);
  return i >= 0 && args[i + 1] ? args[i + 1] : fallback;
}
const shotsDir = path.resolve(arg("--shots", path.join(root, "docs", "assets", "screenshots")));
const bin = arg("--bin", process.env.VIBELINT_BIN || "");
const chromePath =
  process.env.CHROME_PATH ||
  (fs.existsSync("C:/Program Files/Google/Chrome/Application/chrome.exe")
    ? "C:/Program Files/Google/Chrome/Application/chrome.exe"
    : fs.existsSync("C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe")
      ? "C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe"
      : "/usr/bin/google-chrome");

fs.mkdirSync(shotsDir, { recursive: true });
const failures = [];
const passes = [];
function check(cond, label) {
  if (cond) passes.push(label);
  else failures.push(label);
}

const mime = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".svg": "image/svg+xml",
  ".png": "image/png",
  ".json": "application/json",
  ".woff2": "font/woff2",
};
const server = http.createServer((req, res) => {
  let p = decodeURIComponent(req.url.split("?")[0]);
  if (p.endsWith("/")) p += "index.html";
  const file = path.join(root, p);
  if (!file.startsWith(root) || !fs.existsSync(file) || fs.statSync(file).isDirectory()) {
    res.writeHead(404);
    res.end("not found");
    return;
  }
  res.writeHead(200, { "content-type": mime[path.extname(file)] || "application/octet-stream" });
  fs.createReadStream(file).pipe(res);
});
await new Promise((r) => server.listen(0, "127.0.0.1", r));
const base = `http://127.0.0.1:${server.address().port}/`;

const browser = await chromium.launch({ executablePath: chromePath, headless: true });
async function open(url, width, height, opts = {}) {
  const ctx = await browser.newContext({ viewport: { width, height }, acceptDownloads: true });
  if (opts.clipboard) await ctx.grantPermissions(["clipboard-read", "clipboard-write"]).catch(() => {});
  const page = await ctx.newPage();
  const errors = [];
  page.on("console", (m) => {
    if (m.type() === "error") errors.push(`console: ${m.text()}`);
  });
  page.on("pageerror", (e) => errors.push(`pageerror: ${e.message}`));
  page.on("requestfailed", (r) => errors.push(`requestfailed: ${r.url()}`));
  await page.goto(url, { waitUntil: "networkidle" });
  await page.waitForTimeout(250);
  return { ctx, page, errors };
}
async function overflow(page) {
  return page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth + 1);
}

// ---------------------------------------------------------------------------
// Landing page
// ---------------------------------------------------------------------------
{
  const { ctx, page, errors } = await open(base + "site/", 1440, 900, { clipboard: true });
  check((await page.title()).includes("VibeLint"), "landing: title");
  check((await page.locator("h1").textContent()).includes("Who cleans up the mess?"), "landing: headline");
  check(await page.evaluate(() => document.fonts.check('16px "Vazirmatn"')), "landing: Vazirmatn font loaded");
  // Terminal tabs and copy.
  await page.locator("#tab-roast").click();
  check((await page.locator("#terminal-command").textContent()).includes("--roast --lang fa"), "landing: terminal roast tab");
  check((await page.locator("#terminal-output").textContent()).includes("Roast:"), "landing: roast terminal output");
  await page.locator("#tab-diff").click();
  check((await page.locator("#terminal-command").textContent()).includes("diff . --base HEAD"), "landing: terminal diff tab");
  await page.locator("#terminal-copy").click();
  await page.waitForTimeout(120);
  check((await page.locator("#terminal-copy span").textContent()).match(/Copied|کپی شد/) !== null, "landing: terminal copy feedback");
  // Install tabs and copy.
  for (const [tab, needle] of [
    ["windows", "install.ps1"],
    ["linux", "install.sh"],
    ["macos", "install.sh"],
    ["cargo", "cargo install --git"],
    ["manual", "SHA256SUMS"],
  ]) {
    await page.locator(`[data-install-tab="${tab}"]`).click();
    check((await page.locator("#install-command").textContent()).includes(needle), `landing: install tab ${tab}`);
  }
  await page.locator("#install-copy").click();
  await page.waitForTimeout(120);
  check((await page.locator("#install-copy").textContent()).match(/Copied|کپی شد/) !== null, "landing: install copy feedback");
  // Demo project switching and findings.
  const tabs = page.locator("#project-tabs [role=tab]");
  check((await tabs.count()) === 5, "landing: five sample projects");
  for (const [name, expected] of [["Acme Checkout", "100"], ["Acme Billing", "89"], ["Acme Legacy", "90"], ["Acme Rules", "86"], ["Polyglot", "38"]]) {
    await tabs.filter({ hasText: name }).click();
    await page.waitForTimeout(220);
    check((await page.locator("#demo-summary .dial-center strong").textContent()) === expected, `landing: ${name} health score ${expected}`);
    check(!(await overflow(page)), `landing: no overflow after ${name}`);
  }
  // Filter chips and expandable findings on polyglot.
  await page.locator("#finding-filters button", { hasText: /Duplicates/ }).click();
  check((await page.locator("#finding-list details").count()) === 3, "landing: filter duplicates shows 3 findings");
  await page.locator("#finding-list details summary").first().click();
  check(await page.locator("#finding-list details").first().evaluate((n) => n.open), "landing: finding expands");
  await page.locator("#finding-filters button").first().click();
  check((await page.locator("#finding-list details").count()) === 12, "landing: all filter restores 12 findings");
  // Roast.
  await page.locator("#demo-roast-toggle").check();
  const r1 = await page.locator(".roast-quote").textContent();
  check(r1 && r1.length > 5, "landing: roast message shown");
  await page.locator("#demo-roast-again").click();
  const r2 = await page.locator(".roast-quote").textContent();
  check(r1 !== r2, "landing: another roast changes the message");
  // Real CLI roast matches the JS engine at seed 0 (reload so the seed is back to 0).
  await page.reload({ waitUntil: "networkidle" });
  await page.waitForTimeout(250);
  await page.locator("#demo-roast-toggle").check();
  const data = await page.evaluate(() => {
    const p = window.VIBELINT_DEMO.projects.find((x) => x.id === "polyglot");
    return p.report.roast.message;
  });
  const shown = await page.locator(".roast-quote").textContent();
  check(shown === data, "landing: JS roast engine seed 0 matches recorded CLI output");
  // Card theme, image loaded, download.
  await page.locator('[data-card-theme="dark"]').click();
  await page.waitForTimeout(250);
  const imgOk = await page.locator("#demo-card-img").evaluate((img) => img.complete && img.naturalWidth === 1200 && img.naturalHeight === 630);
  check(imgOk, "landing: share card image loads at 1200x630");
  check((await page.locator("#demo-card-img").getAttribute("src")).includes("polyglot-en-dark.png"), "landing: dark card selected");
  const dl = page.waitForEvent("download");
  await page.locator("#demo-downloads a.primary-link").click();
  const download = await dl;
  const pngPath = path.join(os.tmpdir(), `vibelint-web-${Date.now()}.png`);
  await download.saveAs(pngPath);
  const sig = fs.readFileSync(pngPath).subarray(0, 8).toString("hex");
  check(sig === "89504e470d0a1a0a", "landing: card download is a real PNG");
  fs.rmSync(pngPath, { force: true });
  check((await page.locator("#demo-downloads a").count()) === 3, "landing: three download links");
  // Theme + language.
  await page.locator("#theme-toggle").click();
  check((await page.evaluate(() => document.documentElement.dataset.theme)) === "dark", "landing: dark theme applies");
  await page.getByRole("button", { name: "فارسی", exact: true }).first().click();
  await page.waitForTimeout(300);
  check((await page.evaluate(() => document.documentElement.dir)) === "rtl", "landing: Persian RTL");
  check((await page.locator("h1").textContent()).includes("هوش مصنوعی"), "landing: Persian headline");
  check((await page.locator("#demo-summary h3").textContent()).includes("چندزبانه"), "landing: Persian project name");
  check((await page.locator("#demo-card-img").getAttribute("src")).includes("-fa-dark.png"), "landing: Persian dark card");
  check(await page.evaluate(() => document.fonts.check('700 20px "Vazirmatn"', "سلام")), "landing: Persian font shaping available");
  await page.screenshot({ path: path.join(shotsDir, "landing-fa-dark.png") });
  check(errors.length === 0, `landing: no console errors (${errors.join("; ")})`);
  await ctx.close();
}

// Landing responsive widths, both languages and themes.
for (const [w, h] of [[360, 780], [390, 844], [768, 1024], [1024, 768], [1440, 900], [1920, 1080]]) {
  const { ctx, page, errors } = await open(base + "site/", w, h);
  check(!(await overflow(page)), `landing: no horizontal overflow at ${w}px (EN light)`);
  await page.locator("#theme-toggle").click();
  await page.getByRole("button", { name: "فارسی", exact: true }).first().click();
  await page.waitForTimeout(220);
  check(!(await overflow(page)), `landing: no horizontal overflow at ${w}px (FA dark)`);
  check(errors.length === 0, `landing: no errors at ${w}px (${errors.join("; ")})`);
  if (w === 390 || w === 768) {
    await page.evaluate(() => window.scrollTo(0, 0));
    await page.waitForTimeout(120);
    await page.screenshot({ path: path.join(shotsDir, `landing-${w}-fa-dark.png`) });
  }
  await ctx.close();
}

// Mobile navigation.
{
  const { ctx, page, errors } = await open(base + "site/", 360, 780);
  check(!(await page.locator("#primary-nav").evaluate((n) => getComputedStyle(n).display !== "none")), "landing: mobile nav hidden by default");
  await page.locator("#menu-toggle").click();
  check((await page.locator("#menu-toggle").getAttribute("aria-expanded")) === "true", "landing: mobile menu opens");
  check(await page.locator("#primary-nav").isVisible(), "landing: mobile nav visible after open");
  await page.keyboard.press("Escape");
  check((await page.locator("#menu-toggle").getAttribute("aria-expanded")) === "false", "landing: Escape closes mobile menu");
  check(await page.evaluate(() => document.activeElement?.id === "menu-toggle"), "landing: focus returns to menu button");
  await page.locator("#menu-toggle").click();
  await page.locator('#primary-nav a[href="#features"]').click();
  check((await page.locator("#menu-toggle").getAttribute("aria-expanded")) === "false", "landing: nav link closes mobile menu");
  // Tap target sizes for visible primary controls.
  const smallTargets = await page.evaluate(() => {
    const out = [];
    for (const el of document.querySelectorAll("#menu-toggle, #theme-toggle, .lang-switch button, .hero-ctas .btn, .primary-nav a")) {
      const r = el.getBoundingClientRect();
      if (r.width > 0 && r.height > 0 && (r.height < 44 || r.width < 44)) out.push(`${el.id || el.textContent.trim().slice(0, 12)}:${Math.round(r.width)}x${Math.round(r.height)}`);
    }
    return out;
  });
  check(smallTargets.length === 0, `landing: mobile tap targets >= 44px (${smallTargets.join(", ")})`);
  check(errors.length === 0, `landing: mobile menu errors (${errors.join("; ")})`);
  await ctx.close();
}

// ---------------------------------------------------------------------------
// Offline HTML dashboard
// ---------------------------------------------------------------------------
const dashboards = ["clean", "duplicates", "dead", "complex", "polyglot"];
for (const name of dashboards) {
  const { ctx, page, errors } = await open(base + `site/assets/demo/${name}.html`, 1440, 900);
  check((await page.locator(".scoreCenter strong").textContent()).length > 0, `dashboard ${name}: health score visible`);
  check((await page.locator(".hcat").count()) === 4, `dashboard ${name}: four category cards`);
  check((await page.locator("#card-preview").count()) === 1, `dashboard ${name}: card studio canvas`);
  await page.locator("#card-preview").scrollIntoViewIfNeeded();
  await page.waitForTimeout(200);
  await page.screenshot({ path: path.join(os.tmpdir(), `vl-dash-${name}.png`) });
  fs.rmSync(path.join(os.tmpdir(), `vl-dash-${name}.png`), { force: true });
  check(errors.length === 0, `dashboard ${name}: no console errors (${errors.join("; ")})`);
  await ctx.close();
}

// Deep interaction on the polyglot dashboard served over HTTP.
{
  const { ctx, page, errors } = await open(base + "site/assets/demo/polyglot.html", 1440, 900, { clipboard: true });
  // Search via keyboard shortcut.
  await page.keyboard.press("/");
  check(await page.evaluate(() => document.activeElement?.id === "q"), "dashboard: / focuses search");
  await page.locator("#q").fill("DUP001");
  await page.waitForTimeout(150);
  check((await page.locator("#results tr.finding").count()) > 0, "dashboard: search filters findings");
  await page.locator("#q").fill("");
  // Expand first finding and inspect detail.
  await page.locator("#results tr.finding").first().click();
  check((await page.locator(".detail").count()) === 1, "dashboard: finding expands details");
  // Category select filter.
  await page.locator("#rule_id").selectOption("DUP001");
  await page.waitForTimeout(120);
  check((await page.locator("#results tr.finding").count()) === 3, "dashboard: rule filter works");
  await page.locator("#reset").click();
  // Language switch.
  await page.getByRole("button", { name: "فارسی" }).first().click();
  await page.waitForTimeout(280);
  check((await page.evaluate(() => document.documentElement.dir)) === "rtl", "dashboard: Persian RTL");
  check((await page.locator(".scoreCenter strong").textContent()) !== "", "dashboard: score stays after language switch");
  // Roast (the sample HTML reports are generated without --roast, so start with the button).
  if (await page.locator("#roast-start").count()) await page.locator("#roast-start").click();
  await page.waitForTimeout(150);
  const firstRoast = await page.locator(".roastText").textContent();
  check(firstRoast && firstRoast.length > 5, "dashboard: Roast My Code button shows a message");
  await page.locator("#roast-again").click();
  check((await page.locator(".roastText").textContent()).length > 5, "dashboard: another roast works");
  // Card studio: theme, size, project name, PNG + SVG downloads.
  await page.locator("#card-theme").selectOption("dark");
  await page.locator("#card-size").selectOption("square");
  await page.locator("#card-project").fill("پروژه آزمون");
  await page.waitForTimeout(200);
  let dl = page.waitForEvent("download");
  await page.getByRole("button", { name: /دانلود PNG/ }).click();
  let d = await dl;
  const png = path.join(os.tmpdir(), `vl-card-${Date.now()}.png`);
  await d.saveAs(png);
  const bytes = fs.readFileSync(png);
  const w = bytes.readUInt32BE(16);
  const h = bytes.readUInt32BE(20);
  check(bytes.subarray(0, 8).toString("hex") === "89504e470d0a1a0a" && w === 1080 && h === 1080, `dashboard: PNG download is 1080x1080 (${w}x${h})`);
  fs.rmSync(png, { force: true });
  dl = page.waitForEvent("download");
  await page.getByRole("button", { name: /دانلود SVG/ }).click();
  d = await dl;
  const svgPath = path.join(os.tmpdir(), `vl-card-${Date.now()}.svg`);
  await d.saveAs(svgPath);
  const svg = fs.readFileSync(svgPath, "utf8");
  check(svg.includes("<svg") && svg.includes('width="1080"') && svg.includes("پروژه آزمون"), "dashboard: SVG download contains project name and dimensions");
  fs.rmSync(svgPath, { force: true });
  // JSON export.
  dl = page.waitForEvent("download");
  await page.locator(".export").click();
  d = await dl;
  const jsonPath = path.join(os.tmpdir(), `vl-report-${Date.now()}.json`);
  await d.saveAs(jsonPath);
  const exported = JSON.parse(fs.readFileSync(jsonPath, "utf8"));
  check(exported.health && Array.isArray(exported.findings), "dashboard: JSON export is valid");
  fs.rmSync(jsonPath, { force: true });
  await page.evaluate(() => window.scrollTo(0, 0));
  await page.screenshot({ path: path.join(shotsDir, "dashboard-fa.png") });
  check(errors.length === 0, `dashboard: no errors during interactions (${errors.join("; ")})`);
  await ctx.close();
}

// Dashboard responsive widths and file:// loading.
for (const [w, h] of [[360, 780], [390, 844], [768, 1024], [1024, 768], [1920, 1080]]) {
  const { ctx, page, errors } = await open(base + "site/assets/demo/polyglot.html", w, h);
  check(!(await overflow(page)), `dashboard: no horizontal overflow at ${w}px`);
  check(errors.length === 0, `dashboard: no errors at ${w}px (${errors.join("; ")})`);
  await ctx.close();
}
{
  // Offline file:// open must work without any server, with zero network requests.
  const ctx = await browser.newContext({ viewport: { width: 1440, height: 900 }, acceptDownloads: true });
  const page = await ctx.newPage();
  const errors = [];
  const requests = [];
  page.on("console", (m) => { if (m.type() === "error") errors.push(m.text()); });
  page.on("pageerror", (e) => errors.push(e.message));
  page.on("request", (r) => { if (!r.url().startsWith("file://")) requests.push(r.url()); });
  const fileUrl = "file:///" + path.join(root, "site", "assets", "demo", "polyglot.html").replace(/\\/g, "/");
  await page.goto(fileUrl, { waitUntil: "load" });
  await page.waitForTimeout(350);
  check((await page.locator(".scoreCenter strong").textContent()) === "38", "dashboard: file:// offline load renders score");
  check(requests.length === 0, `dashboard: file:// makes zero network requests (${requests.join(", ")})`);
  check(errors.length === 0, `dashboard: file:// has no console errors (${errors.join("; ")})`);
  // Roast button works from file:// too.
  await page.locator("#roast-start").click();
  await page.waitForTimeout(120);
  const before = await page.locator(".roastText").textContent();
  await page.locator("#roast-again").click();
  check((await page.locator(".roastText").textContent()) !== before, "dashboard: roast works from file://");
  await ctx.close();
}

// Optional: insufficient-data dashboard generated with a real binary.
if (bin && fs.existsSync(bin)) {
  const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "vibelint-web-empty-"));
  fs.writeFileSync(path.join(tmp, "README.md"), "nothing to score\n");
  const out = path.join(tmp, "report.html");
  try {
    execFileSync(bin, ["scan", ".", "--format", "html", "-o", "report.html"], { cwd: tmp, stdio: "pipe" });
  } catch {}
  if (fs.existsSync(out)) {
    fs.copyFileSync(out, path.join(root, "site", "assets", "demo", "_tmp-empty.html"));
    const { ctx, page, errors } = await open(base + "site/assets/demo/_tmp-empty.html", 1440, 900);
    check((await page.locator(".scoreCenter strong").textContent()) === "n/a", "dashboard insufficient: shows n/a score");
    check((await page.locator(".healthNotice.insufficient").count()) === 1, "dashboard insufficient: shows explicit notice");
    check((await page.locator(".gradePlate").textContent()) === "n/a", "dashboard insufficient: grade plate is n/a");
    check((await page.locator(".hcat.na").count()) === 4, "dashboard insufficient: categories not scored");
    await page.locator("#card-preview").scrollIntoViewIfNeeded();
    await page.waitForTimeout(200);
    await page.screenshot({ path: path.join(shotsDir, "dashboard-insufficient.png") });
    check(errors.length === 0, `dashboard insufficient: no errors (${errors.join("; ")})`);
    await ctx.close();
    fs.rmSync(path.join(root, "site", "assets", "demo", "_tmp-empty.html"), { force: true });
  }
  fs.rmSync(tmp, { recursive: true, force: true });
}

// Optional: fresh dashboard from the current binary with mocked AI gateway responses.
if (bin && fs.existsSync(bin)) {
  const aiTmp = fs.mkdtempSync(path.join(os.tmpdir(), "vibelint-web-ai-"));
  fs.cpSync(path.join(root, "tests", "fixtures", "polyglot"), aiTmp, { recursive: true });
  execFileSync(bin, ["scan", ".", "--format", "html", "-o", "report.html"], { cwd: aiTmp, stdio: "pipe" });
  const aiHttpFile = path.join(root, "site", "assets", "demo", "_tmp-ai.html");
  fs.copyFileSync(path.join(aiTmp, "report.html"), aiHttpFile);
  const corsHeaders = {
    "Access-Control-Allow-Origin": "*",
    "Access-Control-Allow-Methods": "POST, OPTIONS",
    "Access-Control-Allow-Headers": "content-type",
    "Content-Type": "application/json; charset=utf-8",
  };
  let aiReply = { status: 200, body: { text: "ok" } };
  const gatewayPosts = [];
  async function mockGateway(page) {
    await page.route("https://vibelint.zyrondev.ir/v1/review", async (route) => {
      const req = route.request();
      if (req.method() === "OPTIONS") {
        await route.fulfill({ status: 204, headers: corsHeaders }).catch(() => {});
        return;
      }
      gatewayPosts.push({ raw: req.postData(), body: req.postDataJSON(), headers: req.headers() });
      let reply;
      try {
        reply = typeof aiReply === "function" ? await aiReply() : aiReply;
      } catch {
        reply = { status: 503, body: { error: "unavailable" } };
      }
      await route
        .fulfill({ status: reply.status || 200, headers: corsHeaders, body: JSON.stringify(reply.body) })
        .catch(() => {});
    });
  }
  {
    const { ctx, page, errors } = await open(base + "site/assets/demo/_tmp-ai.html", 1440, 900, { clipboard: true });
    await mockGateway(page);
    check((await page.locator("#ai-panel").count()) === 1, "ai: panel rendered");
    check((await page.locator("#ai-result").textContent()) === "", "ai: no result before consent");
    await page.locator("#ai-panel summary").click();
    check(gatewayPosts.length === 0, "ai: no request on load or opening panel");
    check(await page.locator("#ai-submit").isDisabled(), "ai: send disabled before consent");
    const summaryPreviewText = await page.locator("#ai-preview").textContent();
    const summaryPreview = JSON.parse(summaryPreviewText);
    check(!("level" in summaryPreview) && Array.isArray(summaryPreview.counts), "ai: summary preview is legacy counts payload");
    await page.locator("#ai-consent").check();
    check(!(await page.locator("#ai-submit").isDisabled()), "ai: consent enables send");
    aiReply = {
      status: 200,
      body: { text: "1. Check false positives first\n2. Split the complex function\n3. Add a regression test" },
    };
    await page.locator("#ai-submit").click();
    await page.locator(".aiAnswerBody").waitFor();
    check(gatewayPosts.length === 1, "ai: one request on summary send");
    check(gatewayPosts[0].raw === summaryPreviewText, "ai: request body matches preview exactly");
    check(!JSON.stringify(gatewayPosts[0].body).includes("src/"), "ai: summary request has no paths");
    check((await page.locator(".aiPriority").count()) === 3, "ai: priority markers rendered");
    await page.locator("#ai-copy").click();
    await page.waitForTimeout(150);
    check((await page.evaluate(() => navigator.clipboard.readText())).includes("Check false positives"), "ai: copy response works");
    aiReply = { status: 200, body: { text: '<img src=x onerror="window.__xss=1"> <script>window.__xss=2</script> Priority 1: safe text' } };
    await page.locator("#ai-submit").click();
    await page.waitForFunction(() => document.querySelector(".aiAnswerBody")?.textContent.includes("onerror"));
    check((await page.locator(".aiAnswerBody img").count()) === 0, "ai: response HTML is not injected as markup");
    check((await page.locator(".aiAnswerBody script").count()) === 0, "ai: response script is not injected");
    check((await page.evaluate(() => window.__xss)) === undefined, "ai: injected handler did not run");
    check((await page.locator(".aiAnswerBody").textContent()).includes("<img"), "ai: hostile response shown as text");
    aiReply = { status: 200, body: { text: "Before \x3cthink/\x3e kept \x3c/thinking\x3e After" } };
    await page.locator("#ai-submit").click();
    await page.waitForFunction(() => document.querySelector(".aiAnswerBody")?.textContent.includes("Before"));
    const cleanAnswer = await page.locator(".aiAnswerBody").textContent();
    check(cleanAnswer.includes("After") && cleanAnswer.includes("kept") && !cleanAnswer.includes("hidden reasoning") && !cleanAnswer.includes("thinking"), "ai: self-closing and stray reasoning tags stripped in dashboard");

    await page.locator("#ai-mode").selectOption("findings");
    check(!(await page.locator("#ai-consent").isChecked()), "ai: changing mode resets consent");
    check(await page.locator("#ai-submit").isDisabled(), "ai: send disabled again after mode change");
    const findingsPreview = JSON.parse(await page.locator("#ai-preview").textContent());
    check(findingsPreview.level === "findings" && findingsPreview.findings.length > 0 && findingsPreview.findings.length <= 15, "ai: findings preview uses bounded schema");
    check(!JSON.stringify(findingsPreview).includes("src/") && !JSON.stringify(findingsPreview).includes('"path"'), "ai: findings preview hides paths");
    await page.locator("#ai-consent").check();
    aiReply = { status: 429, body: { error: "limit" } };
    await page.locator("#ai-submit").click();
    await page.locator(".aiFailure").waitFor();
    check((await page.locator(".aiFailure").textContent()).includes("limit"), "ai: quota message shown");
    aiReply = { status: 502, body: { error: "incomplete" } };
    await page.locator(".aiFailure button").click();
    await page.waitForFunction(() => document.querySelector(".aiFailure")?.textContent.includes("incomplete"));
    check((await page.locator(".aiAnswerBody").count()) === 0, "ai: incomplete response never rendered as success");
    aiReply = { status: 503, body: { error: "unavailable" } };
    await page.locator(".aiFailure button").click();
    await page.waitForFunction(() => document.querySelector(".aiFailure")?.textContent.includes("unavailable"));
    check((await page.locator(".aiFailure button").count()) === 1, "ai: retry button shown on failure");
    aiReply = { status: 200, body: { text: "پاسخ ".repeat(40000) + "Review complete" } };
    await page.locator(".aiFailure button").click();
    await page.waitForFunction(() => document.querySelector(".aiAnswerBody")?.textContent.includes("Review complete"));
    check((await page.locator(".aiAnswerBody").textContent()).endsWith("Review complete"), "ai: long reply retains final text");

    await page.locator("#ai-mode").selectOption("context");
    check(await page.locator("#ai-context-fields").isVisible(), "ai: context fields visible");
    await page.locator("#ai-goal").selectOption("prompt");
    await page.locator("#ai-snippet").fill([
      'cfut_example12345',
      'const apiKey = "sk-abcdefghijklmnop";',
      'const clientSecret = "top-secret-value";',
      'const db = "postgres://admin:supersecret@db.internal/app";',
      '-----BEGIN PRIVATE KEY-----',
      'MIIBVgIBADANBgkqSECRETBODY',
      '-----END PRIVATE KEY-----',
      'const jwt = "eyJhbGciOiJIUzI1NiJ9.' + 'A'.repeat(100) + '.sig";',
      'function fix() { return 1; }',
      '',
    ].join("\n"));
    const contextPreview = JSON.parse(await page.locator("#ai-preview").textContent());
    check(contextPreview.level === "context" && contextPreview.goal === "prompt", "ai: context preview has level and goal");
    check(contextPreview.snippet.code.includes("[REDACTED]"), "ai: context preview redacts secret-like assignment");
    check(!contextPreview.snippet.code.endsWith("\n"), "ai: context preview trims trailing newline");
    check(!JSON.stringify(contextPreview).includes("sk-abcdefghijklmnop"), "ai: raw key absent from context preview");
    check(!JSON.stringify(contextPreview).includes("cfut_example12345"), "ai: cloud token hidden");
    check(
      !contextPreview.snippet.code.includes("top-secret-value") &&
        !contextPreview.snippet.code.includes("supersecret") &&
        !contextPreview.snippet.code.includes("A".repeat(100)) &&
        !contextPreview.snippet.code.includes("SECRETBODY"),
      "ai: context preview redacts camelCase, URL credentials, long tokens and inline PEM",
    );
    check(contextPreview.snippet.code.includes("function fix()"), "ai: normal code survives redaction");
    check(!JSON.stringify(contextPreview).includes("src/"), "ai: context preview excludes finding path");
    await page.locator("#ai-consent").check();
    aiReply = { status: 200, body: { text: "Repair prompt: fix the function safely" } };
    await page.locator("#ai-submit").click();
    await page.locator("#ai-copy-prompt").waitFor();
    await page.locator("#ai-copy-prompt").click();
    await page.waitForTimeout(150);
    check((await page.evaluate(() => navigator.clipboard.readText())).includes("Repair prompt"), "ai: copy repair prompt works");
    const sent = gatewayPosts.at(-1);
    check(sent.body.level === "context" && sent.body.goal === "prompt", "ai: context request sent");
    check(sent.body.snippet.code.includes("[REDACTED]") && !sent.raw.includes("sk-abcdefghijklmnop"), "ai: context request contains only redacted snippet");
    check(!("authorization" in sent.headers), "ai: browser request has no API key header");

    aiReply = async () => {
      await new Promise((r) => setTimeout(r, 600));
      return { status: 200, body: { text: "should not appear" } };
    };
    const postsBeforeCancel = gatewayPosts.length;
    await page.locator("#ai-submit").click();
    await page.locator(".aiCancel").waitFor();
    check((await page.locator(".aiLoading").count()) === 1, "ai: loading indicator shown");
    await page.locator(".aiCancel").click();
    await page.waitForFunction(() => document.querySelector(".aiFailure")?.textContent.includes("cancelled"));
    check((await page.locator(".aiAnswerBody").count()) === 0, "ai: cancelled response not rendered");
    check(gatewayPosts.length === postsBeforeCancel + 1, "ai: cancel did not retry");
    const unexpectedErrors = errors.filter(
      (e) => !/status of (429|502|503)/.test(e) && !/requestfailed: https:\/\/vibelint\.zyrondev\.ir\/v1\/review/.test(e),
    );
    check(unexpectedErrors.length === 0, `ai: no page errors (${unexpectedErrors.join("; ")})`);

    await page.getByRole("button", { name: "فارسی" }).first().click();
    await page.waitForTimeout(250);
    check((await page.locator("#ai-panel").count()) === 1, "ai: Persian panel re-rendered");
    await page.locator("#ai-panel summary").click();
    const faPreview = JSON.parse(await page.locator("#ai-preview").textContent());
    check(faPreview.lang === "fa", "ai: Persian preview uses fa language");
    check((await page.locator("#ai-submit").textContent()).includes("ارسال خلاصه"), "ai: Persian send label");
    const firstRow = page.locator("#results tr.finding").first();
    await firstRow.click();
    check((await page.locator(".aiFindingActions button").count()) === 3, "ai: finding detail has three AI actions");
    await page.locator(".aiFindingActions button").first().click();
    await page.waitForTimeout(150);
    check((await page.locator("#ai-mode").inputValue()) === "context" && (await page.locator("#ai-goal").inputValue()) === "explain", "ai: finding action sets context and goal");
    check((await page.locator("#ai-panel").getAttribute("open")) !== null, "ai: finding action opens panel");
    check((await page.locator("#ai-submit").isDisabled()), "ai: context send disabled without snippet");
    await ctx.close();
  }
  {
    const { ctx, page, errors } = await open(base + "site/assets/demo/_tmp-ai.html", 360, 780);
    await page.locator("#ai-panel summary").click();
    await page.locator("#ai-mode").selectOption("context");
    await page.locator("#ai-snippet").fill("const x = 1;");
    check(!(await overflow(page)), "ai: no horizontal overflow at 360px with context fields");
    check(errors.length === 0, `ai: mobile no errors (${errors.join("; ")})`);
    await ctx.close();
  }
  {
    const aiFileUrl = pathToFileURL(path.join(aiTmp, "report.html")).href;
    const { ctx, page, errors } = await open(aiFileUrl, 1440, 900);
    await mockGateway(page);
    check((await page.locator("#ai-panel").count()) === 1, "ai: file:// panel rendered offline");
    await page.locator("#ai-panel summary").click();
    await page.locator("#ai-consent").check();
    aiReply = { status: 200, body: { text: "Offline report with online AI reply" } };
    const postsBefore = gatewayPosts.length;
    await page.locator("#ai-submit").click();
    await page.locator(".aiAnswerBody").waitFor();
    check(gatewayPosts.length === postsBefore + 1, "ai: file:// sends only after consent");
    check((await page.locator(".aiAnswerBody").textContent()).includes("online AI reply"), "ai: file:// renders AI reply");
    check(errors.length === 0, `ai: file:// no errors (${errors.join("; ")})`);
    await ctx.close();
  }
  fs.rmSync(aiHttpFile, { force: true });
  fs.rmSync(aiTmp, { recursive: true, force: true });
}

await browser.close();
server.close();
console.log(JSON.stringify({ passed: passes.length, failed: failures.length, failures }, null, 2));
process.exit(failures.length ? 1 : 0);
