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
import { fileURLToPath } from "node:url";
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

await browser.close();
server.close();
console.log(JSON.stringify({ passed: passes.length, failed: failures.length, failures }, null, 2));
process.exit(failures.length ? 1 : 0);
