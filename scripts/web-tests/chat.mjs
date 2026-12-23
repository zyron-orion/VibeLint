// Playwright checks for the v0.4.0 AI chat workspace, scope/comparison panels,
// theme toggle, report history, exports and mobile/offline behavior. The
// gateway is mocked locally; no network request leaves the machine.
import { chromium } from "playwright-core";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { execFileSync } from "node:child_process";
import { fileURLToPath, pathToFileURL } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(here, "..", "..");
import { arg, captureConsole } from "./helpers.mjs";
const bin = arg("--bin", process.env.VIBELINT_BIN || "");
if (!bin || !fs.existsSync(bin)) {
  console.error("chat.mjs needs --bin PATH or VIBELINT_BIN pointing to a built vibelint binary");
  process.exit(2);
}
const chromePath =
  process.env.CHROME_PATH ||
  (fs.existsSync("C:/Program Files/Google/Chrome/Application/chrome.exe")
    ? "C:/Program Files/Google/Chrome/Application/chrome.exe"
    : "/usr/bin/google-chrome");

const passes = [];
const failures = [];
function check(cond, label) {
  if (cond) passes.push(label);
  else failures.push(label);
}
const tmp = fs.mkdtempSync(path.join(os.tmpdir(), "vibelint-chat-"));
const project = path.join(tmp, "project");
fs.cpSync(path.join(root, "tests", "fixtures", "polyglot"), project, { recursive: true });
fs.mkdirSync(path.join(project, "jsapp", "src"), { recursive: true });
fs.writeFileSync(path.join(project, "jsapp", "package.json"), '{"name":"leak-app","main":"src/main.ts"}\n');
fs.writeFileSync(path.join(project, "jsapp", "src", "main.ts"), "console.log(1);\n");
const mockCredential = "sk-" + "abcdefghijklmnopqrstuvwxyz123456";
fs.writeFileSync(
  path.join(project, "jsapp", "src", "leak.ts"),
  'const apiKey = "' + mockCredential + '";\nexport function deadLeak() { return apiKey; }\n',
);
execFileSync(
  bin,
  ["scan", ".", "--format", "html", "-o", "report.html", "--scan-mode", "full", "--no-cache"],
  { cwd: project, stdio: "pipe" },
);
const reportUrl = pathToFileURL(path.join(project, "report.html")).href;

// Build a comparison report for the dashboard comparison panel checks.
const baseProject = path.join(tmp, "base");
const curProject = path.join(tmp, "current");
fs.cpSync(path.join(root, "tests", "fixtures", "polyglot"), baseProject, { recursive: true });
fs.cpSync(path.join(root, "tests", "fixtures", "polyglot"), curProject, { recursive: true });
fs.mkdirSync(path.join(curProject, "src"), { recursive: true });
fs.mkdirSync(path.join(baseProject, "src"), { recursive: true });
fs.writeFileSync(path.join(curProject, "src", "extra.ts"), "export function extraUnused() { return 9; }\n");
fs.writeFileSync(path.join(baseProject, "src", "removed.ts"), "export function removedOld() { return 1; }\n");
const compareHtml = path.join(tmp, "compare.html");
execFileSync(
  bin,
  ["compare", baseProject, curProject, "--format", "html", "-o", compareHtml, "--no-cache"],
  { stdio: "pipe" },
);

const browser = await chromium.launch({ executablePath: chromePath, headless: true });

function sseBody(text, error) {
  if (error) return `data: ${JSON.stringify({ error })}\n\n`;
  const chunks = [];
  const step = Math.max(12, Math.ceil(text.length / 6));
  for (let i = 0; i < text.length; i += step) {
    chunks.push(`data: ${JSON.stringify({ delta: text.slice(i, i + step) })}\n\n`);
  }
  chunks.push(`data: ${JSON.stringify({ done: true, text })}\n\n`);
  return chunks.join("");
}

async function newPage(width, height, opts = {}) {
  const ctx = await browser.newContext({ viewport: { width, height }, acceptDownloads: true });
  if (opts.clipboard) await ctx.grantPermissions(["clipboard-read", "clipboard-write"]).catch(() => {});
  const page = await ctx.newPage();
  const errors = [];
  page.on("pageerror", (e) => errors.push(`pageerror: ${e.message}`));
  page.on("console", captureConsole(errors));
  return { ctx, page, errors };
}

const posts = [];
let reply = { status: 200, text: "ok" };
let delayMs = 0;
async function mockGateway(page) {
  await page.route("https://vibelint.zyrondev.ir/v1/review", async (route) => {
    const req = route.request();
    if (req.method() === "OPTIONS") {
      await route.fulfill({ status: 204, headers: { "Access-Control-Allow-Origin": "*" } });
      return;
    }
    let body;
    try {
      body = req.postDataJSON();
    } catch {
      body = null;
    }
    posts.push({ raw: req.postData(), body, headers: req.headers() });
    if (delayMs) await new Promise((r) => setTimeout(r, delayMs));
    const current = typeof reply === "function" ? await reply(body) : reply;
    if (current.status && current.status !== 200) {
      await route
        .fulfill({
          status: current.status,
          headers: { "Content-Type": "application/json", "Access-Control-Allow-Origin": "*" },
          body: JSON.stringify({ error: current.error || "unavailable" }),
        })
        .catch(() => {});
      return;
    }
    if (body && body.level === "chat" && body.stream) {
      await route
        .fulfill({
          status: 200,
          headers: { "Content-Type": "text/event-stream; charset=utf-8", "Access-Control-Allow-Origin": "*" },
          body: current.frames ?? sseBody(current.text || "", current.streamError),
        })
        .catch(() => {});
    } else {
      await route
        .fulfill({
          status: 200,
          headers: { "Content-Type": "application/json", "Access-Control-Allow-Origin": "*" },
          body: JSON.stringify({ text: current.text || "" }),
        })
        .catch(() => {});
    }
  });
}

try {
  {
    const { ctx, page, errors } = await newPage(1440, 900, { clipboard: true });
    await mockGateway(page);
    await page.goto(reportUrl, { waitUntil: "load" });
    await page.waitForSelector("#vibelint-chat");
    check((await page.locator("#vibelint-chat").count()) === 1, "chat: workspace rendered");
    check((await page.locator(".aiPanel").count()) === 0, "chat: legacy level menu removed");
    check((await page.locator(".quickAction").count()) === 6, "chat: six quick action cards");
    check(posts.length === 0, "chat: no request on load");
    check((await page.locator("#ai-preview").count()) === 0, "chat: preview dialog not open before ask");
    const leakId = await page.evaluate(() => {
      const d = JSON.parse(document.getElementById("report-data").textContent);
      return d.findings.find((f) => f.location.path === "jsapp/src/leak.ts")?.id || "";
    });
    check(!!leakId, "chat: fixture has a leak finding to test redaction");
    await page.locator(`input[data-finding-select="${leakId}"]`).check({ force: true });
    await page.locator(".quickAction[data-action=smart]").click();
    const filled = await page.inputValue("#chat-input");
    check(filled.length > 10, "chat: quick action fills the question");
    check(posts.length === 0, "chat: quick action alone sends nothing");
    await page.locator("#chat-send").click();
    await page.waitForSelector("#chat-preview-dialog[open]");
    check(await page.locator("#ai-submit").isDisabled(), "chat: send disabled before consent");
    const previewText = await page.locator("#ai-preview").textContent();
    const preview = JSON.parse(previewText);
    check(preview.level === "chat" && preview.action === "smart" && preview.stream === true, "chat: preview uses strict chat schema");
    check(preview.messages.length === 1 && preview.messages[0].role === "user", "chat: preview includes the user question");
    check(Array.isArray(preview.context.counts) && preview.context.findings.length > 0, "chat: context selects counts and findings automatically");
    check(preview.context.findings.length <= 8, "chat: automatic context is bounded");
    check(preview.context.snippets.length > 0, "chat: redacted snippets are selected when available");
    check(!JSON.stringify(preview).includes(mockCredential), "chat: raw key is redacted from snippets");
    check(JSON.stringify(preview.context.snippets).includes("[REDACTED]"), "chat: redaction marker is visible in preview");
    check(!JSON.stringify(preview).includes('"path"'), "chat: finding payloads contain no paths");
    check((await page.locator("#chat-preview-summary").textContent()).length > 10, "chat: preview explains selected data");
    await page.locator("#ai-consent").check();
    check(!(await page.locator("#ai-submit").isDisabled()), "chat: consent enables send");
    reply = {
      status: 200,
      text: '## Plan\n\n- Check `src/leak.ts`\n- Fix the **parser**\n\n```ts\nexport function safe() { return 1; }\n```',
    };
    await page.locator("#ai-submit").click();
    await page.waitForSelector(".chatMsg.fromAi .chatCode");
    check(posts.length === 1, "chat: one request after consent");
    check(posts[0].raw === previewText, "chat: request body matches preview exactly");
    check(!("authorization" in posts[0].headers), "chat: browser request has no API key header");
    check((await page.locator(".chatMdHeading").count()) >= 1, "chat: markdown heading rendered");
    check((await page.locator(".chatMsg.fromAi .chatCode .tok-kw").count()) >= 1, "chat: code is syntax highlighted");
    check((await page.locator(".chatMsg.fromAi").last().textContent()).includes("Fix the parser"), "chat: streaming final text rendered");
    const copyAnswer = page.locator(".chatMsg.fromAi .chatMsgActions .chatCopySmall").first();
    await copyAnswer.click();
    await page.waitForTimeout(120);
    check(
      (await page.evaluate(() => navigator.clipboard.readText())).includes("Fix the **parser**"),
      "chat: copy answer works",
    );
    const copyCode = page.locator(".chatMsg.fromAi .chatCodeHead .chatCopySmall").last();
    await copyCode.click();
    await page.waitForTimeout(120);
    check(
      (await page.evaluate(() => navigator.clipboard.readText())).includes("export function safe()"),
      "chat: copy code block works",
    );

    // Follow-up keeps prior messages and understands the conversation.
    await page.fill("#chat-input", "What should I verify next?");
    await page.locator("#chat-send").click();
    await page.waitForSelector("#chat-preview-dialog[open]");
    const followPreview = JSON.parse(await page.locator("#ai-preview").textContent());
    check(followPreview.messages.length === 3, "chat: follow-up includes previous turns");
    check(followPreview.messages[1].role === "assistant" && followPreview.messages[2].role === "user", "chat: roles are preserved");
    check(!(await page.locator("#ai-consent").isChecked()), "chat: consent resets on every payload");
    await page.locator("#ai-consent").check();
    reply = { status: 200, text: "Verify with tests." };
    await page.locator("#ai-submit").click();
    await page.waitForFunction(
      () => document.querySelectorAll(".chatMsg.fromAi").length === 2 && document.querySelector(".chatMsg.fromAi:last-child")?.textContent.includes("Verify with tests."),
    );
    check((await page.locator(".chatMsg.fromAi").last().textContent()).includes("Verify with tests."), "chat: second answer rendered");

    // Regenerate asks for confirmation again and sends the same user question.
    const postsBeforeRegen = posts.length;
    await page.locator(".chatMsg.fromAi").last().locator(".chatMsgActions .chatCopySmall").nth(1).click();
    await page.waitForSelector("#chat-preview-dialog[open]");
    check(posts.length === postsBeforeRegen, "chat: regenerate waits for confirmation");
    await page.locator("#ai-consent").check();
    reply = { status: 200, text: "Regenerated answer." };
    await page.locator("#ai-submit").click();
    await page.waitForFunction(() => document.querySelector(".chatMsg.fromAi:last-child")?.textContent.includes("Regenerated"));
    check((await page.locator(".chatMsg.fromAi").count()) === 2, "chat: regenerate replaces the last answer");

    // Hostile HTML in an answer is rendered as text, never as markup.
    reply = { status: 200, text: '<img src=x onerror="window.__xss=1"> <script>window.__xss=2</script> **safe**' };
    await page.fill("#chat-input", "Show hostile text");
    await page.locator("#chat-send").click();
    await page.waitForSelector("#chat-preview-dialog[open]");
    await page.locator("#ai-consent").check();
    await page.locator("#ai-submit").click();
    await page.waitForFunction(() => document.querySelector(".chatMsg.fromAi:last-child")?.textContent.includes("onerror"));
    check((await page.locator(".chatMsg.fromAi:last-child img, .chatMsg.fromAi:last-child script").count()) === 0, "chat: answer HTML is not injected");
    check((await page.evaluate(() => window.__xss)) === undefined, "chat: injected handler did not run");
    check((await page.locator(".chatMsg.fromAi:last-child .chatContent strong").textContent()) === "safe", "chat: markdown bold still works");

    // Stop during a delayed response keeps partial state local and does not retry.
    delayMs = 500;
    reply = { status: 200, text: "late answer" };
    const postsBeforeStop = posts.length;
    await page.fill("#chat-input", "Stop this request");
    await page.locator("#chat-send").click();
    await page.waitForSelector("#chat-preview-dialog[open]");
    await page.locator("#ai-consent").check();
    await page.locator("#ai-submit").click();
    await page.waitForSelector(".chatStop:not([hidden])");
    await page.locator(".chatStop").click();
    await page.waitForFunction(() => document.getElementById("chat-status").textContent.includes("stopped"));
    check(posts.length === postsBeforeStop + 1, "chat: stop does not retry");
    check((await page.locator(".chatStoppedNote").count()) === 1, "chat: stopped answer is labelled");
    delayMs = 0;

    // Error states are honest and retryable.
    for (const [status, needle] of [
      [429, "limit"],
      [502, "incomplete"],
      [503, "unavailable"],
    ]) {
      reply = { status, error: "x" };
      await page.fill("#chat-input", `Error ${status}`);
      await page.locator("#chat-send").click();
      await page.waitForSelector("#chat-preview-dialog[open]");
      await page.locator("#ai-consent").check();
      await page.locator("#ai-submit").click();
      await page.waitForFunction(
        (n) => document.getElementById("chat-status").textContent.toLowerCase().includes(n),
        needle,
      );
      check((await page.locator(".chatMsg.fromAi:last-child .chatMsgActions").count()) >= 1, `chat: ${status} shows a retry/regenerate action`);
    }
    reply = { status: 200, text: "Recovered after errors." };
    await page.locator(".chatMsg.fromAi:last-child").getByRole("button", { name: "Retry" }).click();
    await page.waitForSelector("#chat-preview-dialog[open]");
    await page.locator("#ai-consent").check();
    await page.locator("#ai-submit").click();
    await page.waitForFunction(() => document.querySelector(".chatMsg.fromAi:last-child")?.textContent.includes("Recovered"));
    check(true, "chat: retry after error recovers");

    // Advanced settings: scope, snippet toggle, persistence and history.
    check(await page.isHidden("#ai-scope-project") || (await page.locator("#vibelint-chat details.chatAdvanced").evaluate((d) => !d.open)), "chat: advanced settings collapsed by default");
    await page.locator("#vibelint-chat details.chatAdvanced summary").click();
    check(await page.locator("#ai-scope-project").isVisible(), "chat: advanced settings open");
    const snippetsBefore = JSON.parse(previewText).context.snippets.length;
    check(snippetsBefore > 0, "chat: test fixture produced snippet context");
    await page.locator("#vibelint-chat details.chatAdvanced input[type=checkbox]").first().uncheck();
    await page.locator("#vibelint-chat details.chatAdvanced input[type=checkbox]").nth(1).check();
    check((await page.evaluate(() => localStorage.getItem("vibelint.chat.persist"))) === "1", "chat: history opt-in stored locally");
    await page.fill("#chat-input", "Persist this turn");
    await page.locator("#chat-send").click();
    await page.waitForSelector("#chat-preview-dialog[open]");
    const noSnippetPreview = JSON.parse(await page.locator("#ai-preview").textContent());
    check(noSnippetPreview.context.snippets.length === 0, "chat: snippet toggle removes code excerpts");
    await page.locator("#ai-consent").check();
    reply = { status: 200, text: "Persisted answer." };
    await page.locator("#ai-submit").click();
    await page.waitForFunction(() => document.querySelector(".chatMsg.fromAi:last-child")?.textContent.includes("Persisted"));
    const keys = await page.evaluate(() => Object.keys(localStorage).filter((k) => k.startsWith("vibelint.chat.v1.")));
    check(keys.length === 1, "chat: conversation saved under report-scoped key");
    check((await page.evaluate((key) => JSON.parse(localStorage.getItem(key)).length >= 2, keys[0])), "chat: saved history has messages");

    // Selection listener, finding action and opening chat with a selected finding.
    const firstSelect = page.locator("input[data-finding-select]").first();
    await firstSelect.check({ force: true });
    check((await page.locator(".selectionInfo").textContent()).includes("selected"), "findings: selection bar reflects selected finding");
    check((await page.locator(".chatSelectionChip").textContent()).includes("selected"), "chat: composer shows selected findings chip");
    await page.locator("#results tr.finding").first().click();
    check((await page.locator(".aiFindingActions button").count()) === 3, "findings: detail has three AI actions");
    await page.locator(".aiFindingActions button").nth(1).click();
    await page.waitForTimeout(200);
    check((await page.inputValue("#chat-input")).toLowerCase().includes("fix"), "chat: finding fix action fills a focused question");
    check(await firstSelect.isChecked(), "chat: finding action selects the finding for context");

    // Theme toggle and existing sections.
    check((await page.locator("#scope, #languages, #file-tree, #history").count()) === 4, "dashboard: scope, language, tree and history panels rendered");
    check((await page.locator(".themeToggle").count()) === 1, "dashboard: theme toggle rendered");
    await page.locator(".themeToggle").click();
    check((await page.evaluate(() => document.documentElement.dataset.theme)) === "dark", "dashboard: dark mode toggles");
    await page.waitForTimeout(100);
    check(!(await page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth + 1)), "dashboard: dark mode has no overflow");
    await page.locator(".themeToggle").click();
    check((await page.evaluate(() => document.documentElement.dataset.theme)) !== "dark", "dashboard: light mode restores");

    // Export summary download is real and contains report facts.
    const [download] = await Promise.all([
      page.waitForEvent("download"),
      page.locator(".exportActions .action").first().click(),
    ]);
    check(download.suggestedFilename() === "vibelint-summary.md", "dashboard: summary export downloads Markdown");
    const contextIssues = errors.filter((e) => !/Failed to load resource|net::ERR/.test(e));
    check(contextIssues.length === 0, `chat: no page errors (${contextIssues.join("; ")})`);

    // Persian language switch keeps chat mounted with restored conversation.
    await page.locator("header .switch button").nth(1).click();
    await page.waitForTimeout(450);
    check((await page.getAttribute("html", "dir")) === "rtl", "rtl: Persian direction set");
    check((await page.locator("#vibelint-chat").count()) === 1, "rtl: chat re-mounted after switch");
    check((await page.locator(".chatMsg").count()) >= 2, "rtl: conversation kept after switch");
    check((await page.locator(".quickAction").first().textContent()).includes("تحلیل هوشمند"), "rtl: quick actions localized");
    await page.fill("#chat-input", "قدم بعدی چیست؟");
    await page.locator("#chat-send").click();
    await page.waitForSelector("#chat-preview-dialog[open]");
    const faPreview = JSON.parse(await page.locator("#ai-preview").textContent());
    check(faPreview.lang === "fa", "rtl: Persian preview uses fa language");
    check((await page.locator("#ai-submit").textContent()).includes("ارسال"), "rtl: consent send label localized");
    await page.locator("#chat-preview-dialog .chatIconBtn").click();
    check(!(await page.locator("#chat-preview-dialog").evaluate((d) => d.open)), "chat: dialog closes with its close button");
    check(!(await page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth + 1)), "rtl: no horizontal overflow at 1440px");

    // Reload restores opt-in history.
    await page.reload({ waitUntil: "load" });
    await page.waitForSelector("#vibelint-chat");
    check((await page.locator(".chatMsg").count()) >= 2, "chat: opted-in conversation restored after reload");
    await page.locator(".chatPanel .chatHead .chatSecondary").click();
    check((await page.locator(".chatMsg").count()) === 0, "chat: new chat clears restored conversation");
    check((await page.locator(".chatEmpty").count()) === 1, "chat: empty state explains how to start");
    await ctx.close();
  }

  // Mobile layout at 360px, light and dark, with advanced settings open.
  {
    const { ctx, page, errors } = await newPage(360, 780);
    await page.goto(reportUrl, { waitUntil: "load" });
    await page.waitForSelector("#vibelint-chat");
    await page.locator("#vibelint-chat details.chatAdvanced summary").click();
    await page.locator(".quickAction[data-action=fix]").click();
    check(!(await page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth + 1)), "mobile: no horizontal overflow at 360px");
    const tapTargets = await page.locator("#vibelint-chat button, #vibelint-chat select, #vibelint-chat input:not([type=checkbox]), #vibelint-chat summary, #vibelint-chat textarea").evaluateAll((els) =>
      els.filter((e) => !e.hidden && e.offsetParent !== null).map((e) => Math.round(e.getBoundingClientRect().height)),
    );
    check(tapTargets.every((h) => h >= 40), "mobile: chat controls keep usable tap height");
    await page.locator(".themeToggle").click();
    check(!(await page.evaluate(() => document.documentElement.scrollWidth > window.innerWidth + 1)), "mobile: no overflow in dark mode");
    check(errors.length === 0, `mobile: no page errors (${errors.join("; ")})`);
    await ctx.close();
  }

  // Comparison report shows before/after metrics and change lists without Git.
  {
    const { ctx, page, errors } = await newPage(1280, 900);
    await page.goto(pathToFileURL(compareHtml).href, { waitUntil: "load" });
    await page.waitForSelector("#comparison");
    const text = await page.locator("#comparison").textContent();
    check(text.includes("Snapshot comparison") && text.includes("Before") && text.includes("After"), "compare: before/after table rendered");
    check((await page.locator("#comparison .compareTable tbody tr").count()) >= 6, "compare: metric rows present");
    check(/new/i.test(text) && /fixed/i.test(text) && /remaining/i.test(text), "compare: new, fixed and remaining findings shown");
    check((await page.locator("#comparison .comparePaths").count()) >= 1, "compare: changed/added/removed path lists shown");
    check(errors.length === 0, `compare: no page errors (${errors.join("; ")})`);
    await ctx.close();
  }

  // Exercise a real report against an intercepted endpoint. No credential leaves this test.
  {
    const { ctx, page } = await newPage(1280, 900);
    await mockGateway(page);
    await page.goto(reportUrl);
    const ask = async question => {
      await page.fill("#chat-input", question);
      await page.click("#chat-send");
      await page.waitForSelector("#chat-preview-dialog[open]");
      return page.textContent("#ai-preview");
    };
    const submit = async () => {
      await page.check("#ai-consent");
      await page.click("#ai-submit");
      await page.waitForSelector(".fromAi:last-child .chatMsgActions");
    };
    await page.click(".chatAdvanced summary");
    await page.locator(".chatAdvanced input[type=checkbox]").nth(1).check();
    const first = await ask('password="demo string" postgres://user:example@host');
    check(!first.includes("demo string") && !first.includes("user:example") && first.includes("[REDACTED]"), "chat: preview sanitizes credentials");
    reply = {frames:'data: {"delta":"Partial text"}\n\n'};
    await submit();
    check(posts.at(-1).raw === first, "chat: approved bytes match request");
    check(await page.locator(".fromAi:last-child .chatErrorBox").isVisible(), "chat: missing stream finish shows error");
    check(!(await page.evaluate(()=>JSON.stringify(localStorage))).includes("demo string"), "chat: storage redacts original question");
    for (let i=0; i<5; i++) {
      const question = "م".repeat(3890) + i;
      const preview = await ask(question);
      check(Buffer.byteLength(preview)<=32768 && JSON.parse(preview).messages.at(-1).content === question, "chat: UTF-8 budget and current question "+i);
      check(!preview.includes("Partial text"), "chat: no partial context "+i);
      reply = {text:"Answer "+i};
      await submit();
    }
    await ask("Limit test");
    reply = {status:503,error:"capacity"};
    await submit();
    check((await page.innerText(".fromAi:last-child")).includes("rate limited"), "chat: safe capacity error");
    await ctx.close();
  }

  {
    const { ctx, page } = await newPage(1280, 900);
    await mockGateway(page);
    await page.goto(reportUrl);
    const partial = "شروع " + "پاسخ طولانی ".repeat(1200) + "TAIL123";
    reply = { frames: "data: " + JSON.stringify({delta:partial}) + "\n\ndata: " + JSON.stringify({error:"incomplete",reason:"length"}) + "\n\n" };
    await page.fill("#chat-input", "Explain the report");
    await page.click("#chat-send");
    await page.check("#ai-consent");
    await page.click("#ai-submit");
    await page.waitForSelector(".resumeAnswer");
    check((await page.textContent(".fromAi:last-child")).includes(partial), "chat: full received partial preserved");
    const count = posts.length;
    await page.click(".resumeAnswer");
    const preview = JSON.parse(await page.textContent("#ai-preview"));
    check(posts.length === count && !await page.isChecked("#ai-consent"), "chat: continuation requires fresh consent");
    check(preview.messages.at(-2).content.endsWith("TAIL123"), "chat: continuation includes tail");
    reply = {text:"4. Completed next step.\n\n5. Final check."};
    await page.check("#ai-consent");
    await page.click("#ai-submit");
    await page.waitForSelector(".fromAi:last-child .chatMsgActions");
    check((await page.textContent(".fromAi:last-child")).includes("Completed next step."), "chat: continuation visible");
    check((await page.locator(".fromAi:last-child ol").evaluateAll(nodes=>nodes.map(n=>n.start))).join(",")==="4,5", "chat: separated list items preserve numbering across continuations");
    await ctx.close();
  }

  // Offline file:// report with mocked online reply still requires consent.
  {
    const { ctx, page, errors } = await newPage(1280, 900);
    await mockGateway(page);
    const postsBefore = posts.length;
    await page.goto(reportUrl, { waitUntil: "load" });
    await page.waitForSelector("#vibelint-chat");
    check(posts.length === postsBefore, "offline: no network request when opening report");
    await page.fill("#chat-input", "Hello offline");
    await page.locator("#chat-send").click();
    await page.waitForSelector("#chat-preview-dialog[open]");
    check(posts.length === postsBefore, "offline: no network request before consent");
    await page.locator("#ai-consent").check();
    reply = { status: 200, text: "Offline report with online answer" };
    await page.locator("#ai-submit").click();
    await page.waitForFunction(() => document.querySelector(".chatMsg.fromAi")?.textContent.includes("online answer"));
    check(posts.length === postsBefore + 1, "offline: file:// chat sends after consent");
    check(errors.length === 0, `offline: no page errors (${errors.join("; ")})`);
    await ctx.close();
  }
} finally {
  await browser.close();
  fs.rmSync(tmp, { recursive: true, force: true });
}

console.log(JSON.stringify({ passed: passes.length, failed: failures.length, failures }, null, 2));
process.exit(failures.length ? 1 : 0);
