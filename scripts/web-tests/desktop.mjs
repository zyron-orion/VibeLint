// Exercise the v0.4.0 desktop frontend without native WebView2 or a real file
// picker. Tauri IPC, events, drag-and-drop, cancellation and progress are
// mocked in the browser; native picker/WebView behavior is tested separately.
import { chromium } from "playwright-core";
import { readFile } from "node:fs/promises";
import assert from "node:assert/strict";
const assets = new URL("../../desktop/ui/", import.meta.url);
const browser = await chromium.launch({ executablePath: process.env.CHROME_PATH, headless: true });
try {
  const page = await browser.newPage({ viewport: { width: 880, height: 680 }, locale: "en-US" });
  const errors = [];
  page.on("pageerror", (e) => errors.push(String(e)));
  await page.route("**/*", async (route) => {
    const name = new URL(route.request().url()).pathname.slice(1);
    if (!["index.html", "style.css", "app.js", "vazirmatn.woff2", "favicon.svg"].includes(name)) return route.abort();
    const types = { html: "text/html", css: "text/css", js: "text/javascript", woff2: "font/woff2", svg: "image/svg+xml" };
    await route.fulfill({ body: await readFile(new URL(name, assets)), contentType: types[name.split(".").pop()] });
  });
  await page.addInitScript(() => {
    window.calls = [];
    window.listeners = {};
    window.historyEntries = [{
      name: "previous-app", path: "C:/Dev/previous-app", kind: "folder", analyzed: 21, failed: 0,
      findings: 5, health_score: 74, mode: "smart", at: 1766000000, report: "C:/Data/latest.html",
    }];
    const folder = {
      kind: "folder", name: "sample-app", path: "C:/Dev/sample-app", format: "folder",
      compressed_size: null, uncompressed_size: null, uncompressed_is_estimate: false,
      files: 12, directories: 0, languages: { typescript: 8, json: 1 }, project_roots: ["."],
      skipped_entries: 2, warnings: [],
    };
    const archive = {
      kind: "archive", name: "project.zip", path: "C:/Dev/project.zip", format: "zip",
      compressed_size: 2048, uncompressed_size: 8192, uncompressed_is_estimate: true,
      files: 4, directories: 1, languages: { typescript: 2, json: 1 }, project_roots: ["."],
      skipped_entries: 1, warnings: ["nested archive detected; recursion depth limit reached"],
    };
    window.__TAURI__ = {
      event: {
        listen: async (name, handler) => {
          window.listeners[name] = handler;
          return () => {};
        },
      },
      webview: { getCurrentWebview: () => ({ onDragDropEvent: (f) => { window.drop = f; } }) },
      core: {
        invoke: async (cmd, args) => {
          window.calls.push([cmd, args]);
          if (cmd === "choose_folder") return "C:/Dev/sample-app";
          if (cmd === "choose_archive") return "C:/Dev/project.zip";
          if (cmd === "clear_history") { window.historyEntries=[]; return; }
          if (cmd === "scan_history") return window.historyEntries.slice();
          if (cmd === "inspect_target") {
            if (args.path === "C:/Dev/sample-app") return folder;
            if (args.path === "C:/Dev/project.zip") return archive;
            if (args.path === "C:/empty") throw "empty";
            if (args.path === "C:/secret.7z") throw "archive-encrypted";
            throw "path";
          }
          if (cmd === "check_share") {
            const light = window.shareLight || "red";
            if (light === "cancel") return new Promise((_,reject)=>{window.cancelJob=()=>reject("cancelled")});
            const findings = light==="green" ? [] : light==="yellow" ?
              [{path:"logs/", rule:"warning", message:"Check skipped file",action:"review"}] : [
              {path:".env",rule:"env",message:"Environment file",action:"remove"},
              {path:"src/config.ts",line:18,rule:"token",message:"Possible access token",action:"clean"},
              {path:window.innerWidth<=480?"<img src=x>"+"z".repeat(220):"node_modules/",rule:"deps",message:"Dependencies",action:"remove"}];
            return {report:{light,summary:{files_checked:68,files_content_scanned:64,findings:findings.length,coverage_gaps:light==="yellow"?1:0},findings},
              descriptions:{env:"فایل محیطی",token:"توکن دسترسی احتمالی",deps:"پوشهٔ وابستگی‌ها"}};
          }
          if (cmd === "analyze_target") {
            if (args.path === "C:/empty") throw "empty";
            return await new Promise((resolve, reject) => {
              window.finish = () => {
                const entry = {
                  name: args.path.split("/").pop(), path: args.path, kind: args.path.endsWith(".zip") ? "archive" : "folder",
                  analyzed: 4, failed: 1, findings: 2, health_score: 88, mode: args.mode || "smart",
                  at: 1766003600, report: "C:/Data/latest.html",
                };
                if (args.remember) window.historyEntries = window.historyEntries.filter((e) => e.path !== entry.path).concat([entry]);
                resolve({ analyzed: 4, failed: 1, findings: 2, opened: true, report: "C:/Data/latest.html", health_score: 88 });
              };
              window.cancelJob = () => reject("cancelled");
            });
          }
          if (cmd === "cancel_scan") {
            if (window.cancelJob) { window.cancelJob(); window.cancelJob = null; }
            return true;
          }
          if (cmd === "reopen") return null;
        },
      },
    };
  });
  await page.goto("http://desktop.test/index.html");
  await page.evaluate(() => document.fonts.ready);
  const capture = async (lang) => {
    if (process.env.SHOTS) await page.screenshot({ path: process.env.SHOTS + "/desktop-" + lang + ".png", fullPage: true });
  };
  const calls = () => page.evaluate(() => window.calls.map(([cmd, args]) => [cmd, args ?? null]));

  // Three explicit entry choices in English.
  assert.equal(await page.textContent("#open-folder"), "Open Folder");
  assert.equal(await page.textContent("#open-archive"), "Open Archive");
  assert.equal(await page.textContent("#drop-title"), "Drag & Drop");
  assert(await page.isDisabled("#go"));
  assert.equal(await page.locator("#go").getAttribute("aria-disabled"), null);
  await capture("en");

  // Persian labels and RTL direction.
  await page.click("#fa");
  assert.equal(await page.getAttribute("html", "dir"), "rtl");
  assert.equal(await page.textContent("#open-folder"), "انتخاب پوشه");
  assert.equal(await page.textContent("#open-archive"), "انتخاب فایل فشرده");
  assert.equal(await page.textContent("#drop-title"), "کشیدن و رها کردن");
  await capture("fa");
  await page.click("#en");

  // Native folder picker -> backend inspect -> metadata preview.
  await page.click("#choose-folder");
  await page.waitForSelector("#preview:not([hidden])");
  assert.equal(await page.textContent("#preview-name"), "sample-app");
  assert.match(await page.textContent("#preview-grid"), /12/);
  assert.match(await page.textContent("#preview-grid"), /TypeScript/);
  assert.match(await page.textContent("#preview-grid"), /2/);
  assert.equal(await page.isDisabled("#go"), false);
  await capture("preview");

  // Start scan, receive real-shaped progress events, then cancel.
  await page.click("#go");
  assert(await page.isDisabled("#go"));
  assert.equal(await page.isHidden("#cancel"), false);
  await page.evaluate(() => window.listeners["scan-progress"]({
    payload: {
      phase: "analyzing", current: 2, total: 5, path: "src/main.ts", message: "batch 1: parsing 5 file(s)",
      elapsed_ms: 1500, files_per_second: 4, eta_seconds: 12,
    },
  }));
  assert.equal(await page.textContent("#progress-phase"), "Analyzing source");
  assert.equal(await page.textContent("#progress-count"), "2 / 5");
  assert.equal(await page.getAttribute("#progress-track", "aria-valuenow"), "40");
  assert.match(await page.textContent("#progress-detail"), /batch 1/);
  assert.match(await page.textContent("#progress-metrics"), /files\/s/);
  assert.match(await page.textContent("#progress-metrics"), /12s/);
  await capture("progress");
  await page.click("#cancel");
  await page.waitForSelector("#result", { state: "hidden" });
  assert.match(await page.textContent("#status"), /Analysis cancelled/);
  assert.equal(await page.isHidden("#progress"), true);
  assert.equal(await page.isDisabled("#go"), false);

  // Error is bilingual and switches live.
  await page.click("#fa");
  assert.match(await page.textContent("#status"), /تحلیل لغو شد/);
  await page.click("#en");
  assert.match(await page.textContent("#status"), /Analysis cancelled/);

  // Native archive picker -> archive preview (format, sizes, count, warnings).
  await page.click("#choose-archive");
  await page.waitForFunction(() => document.getElementById("preview-name").textContent === "project.zip");
  assert.equal(await page.textContent("#preview-kind"), "Archive");
  const grid = await page.textContent("#preview-grid");
  assert.match(grid, /ZIP/);
  assert.match(grid, /2\.0 KB/);
  assert.match(grid, /≈ 8\.0 KB/);
  assert.match(grid, /TypeScript/);
  assert.equal(await page.isHidden("#preview-warnings"), false);
  assert.match(await page.textContent("#preview-warnings"), /nested archive detected/);
  await capture("archive-preview");

  // Successful scan + reopen dashboard.
  await page.check("#savePaths");
  await page.click("#go");
  await page.evaluate(() => window.listeners["scan-progress"]({
    payload: { phase: "generating", current: 0, total: null },
  }));
  assert.equal(await page.textContent("#progress-phase"), "Building report");
  assert.equal(await page.getAttribute("#progress-track", "class"), "track indeterminate");
  await page.evaluate(() => window.finish());
  await page.waitForSelector("#result:not([hidden])");
  assert.match(await page.textContent("#result-summary"), /4 files analyzed/);
  assert.match(await page.textContent("#result-summary"), /2 findings/);
  assert.match(await page.textContent("#result-summary"), /1 failed/);
  assert.match(await page.textContent("#result-summary"), /88\/100/);
  assert.equal(await page.textContent("#path"), "C:/Data/latest.html");
  assert.equal(await page.locator(".recentItem").count(), 2);
  assert.equal(await page.isHidden("#trend"), false);
  assert.equal(await page.locator("#trend svg").count(), 1);
  await page.click("#again");
  await capture("result");
  const log = (await calls()).filter(([c]) => c !== "scan_history");
  assert.deepEqual(log.map(([c]) => c), [
    "choose_folder", "inspect_target", "analyze_target", "cancel_scan",
    "choose_archive", "inspect_target", "analyze_target", "reopen",
  ]);
  const inspectFolder = log[1][1];
  const inspectArchive = log[5][1];
  const analyzeFolder = log[2][1];
  const analyzeArchive = log[6][1];
  assert.equal(inspectFolder.path, "C:/Dev/sample-app");
  assert.equal(inspectFolder.profile, "normal");
  assert.equal(inspectFolder.mode, "smart");
  assert.deepEqual(inspectFolder.include, []);
  assert.equal(inspectArchive.path, "C:/Dev/project.zip");
  assert.equal(inspectArchive.mode, "smart");
  assert.equal(analyzeFolder.path, "C:/Dev/sample-app");
  assert.equal(analyzeFolder.fa, false);
  assert.equal(analyzeFolder.mode, "smart");
  assert.equal(analyzeFolder.memoryMb, 64);
  assert.equal(analyzeFolder.threads, null);
  assert.equal(analyzeArchive.path, "C:/Dev/project.zip");

  // Drag and drop: rejected multiple paths, encrypted archive error, and single path inspect.
  await page.evaluate(() => window.drop({ payload: { type: "enter", paths: [] } }));
  assert(await page.evaluate(() => document.getElementById("dropzone").classList.contains("over")));
  await page.evaluate(() => window.drop({ payload: { type: "drop", paths: ["a.zip", "b.zip"] } }));
  assert.match(await page.textContent("#status"), /Drop exactly one/);
  assert(await page.isDisabled("#go"));
  await page.click("#fa");
  assert.match(await page.textContent("#status"), /فقط یک پوشه/);
  await page.click("#en");
  await page.evaluate(() => window.drop({ payload: { type: "drop", paths: ["C:/secret.7z"] } }));
  await page.waitForFunction(() => /Password-protected/.test(document.getElementById("status").textContent));
  assert.equal(await page.isHidden("#preview"), true);
  await page.click("#fa");
  assert.match(await page.textContent("#status"), /رمزدار/);
  await page.click("#en");
  // Drop a valid archive path.
  await page.evaluate(() => window.drop({ payload: { type: "drop", paths: ["C:/Dev/project.zip"] } }));
  await page.waitForFunction(() => document.getElementById("preview-name").textContent === "project.zip");
  assert.equal(await page.isDisabled("#go"), false);
  // Empty-target error path from the backend.
  await page.evaluate(() => window.drop({ payload: { type: "drop", paths: ["C:/empty"] } }));
  await page.waitForFunction(() => /No supported source files/.test(document.getElementById("status").textContent));
  await page.click("#fa");
  assert.match(await page.textContent("#status"), /هیچ فایل منبع/);
  await page.click("#en");

  // Theme toggles, persists, and scan controls expose mode, memory and threads.
  await page.evaluate(() => window.drop({ payload: { type: "drop", paths: ["C:/Dev/sample-app"] } }));
  await page.waitForSelector("#preview:not([hidden])");
  assert.equal(await page.locator(".themeBtn").count(), 1);
  await page.click("#theme");
  assert.equal(await page.getAttribute("html", "data-theme"), "dark");
  assert.equal(await page.getAttribute("#theme", "aria-pressed"), "true");
  await page.click("#theme");
  assert.equal(await page.getAttribute("html", "data-theme"), "light");
  assert.equal(await page.locator("#scan-mode option").count(), 3);
  assert.equal(await page.inputValue("#scan-mode"), "smart");
  assert.equal(await page.isHidden("#include-wrap"), true);
  await page.selectOption("#scan-mode", "custom");
  assert.equal(await page.isHidden("#include-wrap"), false);
  await page.fill("#include-patterns", "src/**, tests/**");
  await page.selectOption("#memory-mb", "128");
  await page.selectOption("#threads", "4");
  await page.waitForFunction(() => window.calls.some(([c, a]) => c === "inspect_target" && a.mode === "custom" && a.include.length === 2));
  await page.click("#go");
  await page.evaluate(() => window.finish());
  await page.waitForSelector("#result:not([hidden])");
  const customCall = (await calls()).filter(([c, a]) => c === "analyze_target" && a.mode === "custom").pop();
  assert.equal(customCall[1].memoryMb, 128);
  assert.equal(customCall[1].threads, 4);
  assert.deepEqual(customCall[1].include, ["src/**", "tests/**"]);
  await page.selectOption("#scan-mode", "smart");

  // Language choice persists across reloads.
  await page.click("#fa");
  await page.reload();
  assert.equal(await page.getAttribute("html", "lang"), "fa");
  assert.equal(await page.getAttribute("html", "dir"), "rtl");

  // No horizontal overflow at the minimum window size, including long paths.
  await page.setViewportSize({ width: 480, height: 560 });
  await page.evaluate(() => window.drop({ payload: { type: "drop", paths: ["C:/" + "x".repeat(240) + ".zip"] } }));
  assert(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth));
  await page.click("#en");
  await page.evaluate(() => window.drop({ payload: { type: "drop", paths: ["C:/Dev/project.zip"] } }));
  await page.waitForSelector("#preview:not([hidden])");
  assert(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth));
  await page.evaluate(() => window.scrollTo(0,0));
  await page.waitForFunction(() => window.scrollY === 0);
  const area = await page.locator("#go").boundingBox();
  assert(area.y >= 0 && area.y + area.height <= 560, "scan must remain in view");
  await page.selectOption("#profile","large");
  await page.waitForFunction(() => window.calls.some(([c,a]) => c === "inspect_target" && a.profile === "large"));
  await capture("mobile");
  assert.deepEqual(errors, []);
  assert.equal(analyzeFolder.remember,false);
  assert.equal(analyzeArchive.remember,true);
  await page.uncheck("#savePaths");
  await page.check("#pair");
  assert(await page.isDisabled("#go"));
  await page.click("#prevArchive");
  assert(await page.isDisabled("#go"));
  await page.click("#prevFolder");
  await page.click("#go");
  await page.waitForFunction(()=>window.calls.some(([c,a])=>c==="analyze_target" && a.baseline==="C:/Dev/sample-app" && !a.remember));
  await page.evaluate(()=>window.finish());
  await page.waitForSelector("#result:not([hidden])");
  page.once("dialog",d=>d.accept());
  await page.click("#erasePaths");
  await page.waitForFunction(()=>!document.querySelector(".recentItem"));
  // Switching tasks keeps the selected input but ignores code-only options.
  await page.click("#shareMode");
  assert.equal(await page.isVisible("#scan-mode"),false);
  assert.equal(await page.isVisible("#pair"),false);
  await page.click("#go");
  await page.waitForSelector("#shareResult:not([hidden])");
  assert.equal(await page.textContent("#verdict"),"Do not share yet");
  assert.deepEqual(Object.keys((await calls()).filter(([c])=>c==="check_share").at(-1)[1]).sort(),["path","profile"]);
  assert.equal(await page.locator("#shareGroups img").count(),0);
  assert(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth));
  await page.click("#fa");
  assert.equal(await page.textContent("#verdict"),"فعلاً ارسال نکنید");
  assert((await page.textContent("#shareGroups")).includes("فایل محیطی"));
  await page.setViewportSize({width:880,height:680});
  await page.click("#go");
  await page.waitForSelector("#shareResult:not([hidden])");
  await capture("share-fa");
  await page.click("#theme");
  await capture("share-dark");
  await page.evaluate(()=>window.shareLight="yellow");
  await page.click("#choose-folder");
  assert(await page.isHidden("#shareResult"));
  await page.click("#go");
  await page.waitForSelector("#shareWarning:not([hidden])");
  assert.equal(await page.getAttribute("#shareResult","data-light"),"yellow");
  await page.evaluate(()=>window.shareLight="green");
  await page.click("#go");
  await page.waitForSelector("#shareResult[data-light=green]");
  assert.equal(await page.locator("#shareGroups details").count(),0);
  await page.evaluate(()=>window.shareLight="cancel");
  await page.click("#go");
  assert(await page.isDisabled("#codeMode"));
  await page.click("#cancel");
  await page.waitForSelector("#cancel",{state:"hidden"});
  assert(await page.isHidden("#shareResult"));
  await page.click("#codeMode");
  await page.waitForSelector("#preview:not([hidden])");
  assert(await page.isVisible("#scan-mode"));
  assert.deepEqual(errors, []);
  console.log("Desktop UI checks passed");
} finally {
  await browser.close();
}
