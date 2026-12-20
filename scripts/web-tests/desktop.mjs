// Exercise the desktop frontend without native WebView2 or a real file picker.
import { chromium } from "playwright-core";
import { readFile } from "node:fs/promises";
import assert from "node:assert/strict";
const assets = new URL("../../desktop/ui/", import.meta.url);
const browser = await chromium.launch({executablePath: process.env.CHROME_PATH, headless: true});
try {
  const page = await browser.newPage({viewport:{width:880,height:680},locale:"en-US"});
  const errors=[];
  page.on("pageerror", e=>errors.push(String(e)));
  await page.route("**/*", async route=>{
    const name=new URL(route.request().url()).pathname.slice(1);
    if(!["index.html","style.css","app.js","vazirmatn.woff2","favicon.svg"].includes(name))return route.abort();
    const types={html:"text/html",css:"text/css",js:"text/javascript",woff2:"font/woff2",svg:"image/svg+xml"};
    await route.fulfill({body:await readFile(new URL(name,assets)),contentType:types[name.split(".").pop()]});
  });
  await page.addInitScript(()=>{
    window.calls=[];
    window.__TAURI__={
      webview:{getCurrentWebview:()=>({onDragDropEvent:f=>{window.drop=f;}})},
      core:{invoke:async(cmd,args)=>{
        calls.push([cmd,args]);
        if(cmd==="choose")return "C:/Dev/نمونه";
        if(cmd==="analyze"){
          if(args.folder==="C:/empty")throw "empty";
          await new Promise(resolve=>{window.finish=resolve});
          return {analyzed:4,failed:1,findings:2,opened:true,report:"C:/Data/latest.html"};
        }
      }}
    };
  });
  await page.goto("http://desktop.test/index.html");
  await page.evaluate(()=>document.fonts.ready);
  const capture=async lang=>{
    if(process.env.SHOTS)await page.screenshot({path:process.env.SHOTS+"/desktop-"+lang+".png",fullPage:true});
  };
  assert(await page.isDisabled("#go"));
  await capture("en");
  await page.click("#fa");
  assert.equal(await page.getAttribute("html","dir"),"rtl");
  await capture("fa");
  await page.click("#pick");
  assert.equal(await page.textContent("#name"),"نمونه");
  await page.click("#go");
  assert(await page.isDisabled("#go"));
  await page.evaluate(()=>finish());
  await page.waitForSelector("#again");
  await page.click("#again");
  assert.deepEqual(await page.evaluate(()=>calls),[["choose",undefined],["analyze",{folder:"C:/Dev/نمونه",fa:true}],["reopen",undefined]]);
  await page.reload();
  assert.equal(await page.getAttribute("html","lang"),"fa");
  await page.evaluate(()=>drop({payload:{type:"drop",paths:["a","b"]}}));
  assert(await page.isDisabled("#go"));
  await page.evaluate(()=>drop({payload:{type:"drop",paths:["C:/empty"]}}));
  await page.click("#go");
  assert.match(await page.textContent("#status"),/تحلیلی/);
  await page.click("#en");
  assert.match(await page.textContent("#status"),/No supported/);
  await page.setViewportSize({width:480,height:560});
  await page.evaluate(()=>drop({payload:{type:"drop",paths:["C:/"+"x".repeat(210)]}}));
  assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth));
  assert.deepEqual(errors,[]);
  console.log("Desktop UI checks passed");
} finally {await browser.close();}
