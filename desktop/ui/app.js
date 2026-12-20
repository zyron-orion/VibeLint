"use strict";
const $ = id => document.getElementById(id);
const api = window.__TAURI__;
let fa = navigator.language.startsWith("fa"), folder = "", busy = false, result, error;
try { fa = (localStorage.getItem("language") || (fa ? "fa":"en")) === "fa"; } catch {}
const t = (en,ir) => fa ? ir : en;
const errors = {
  folder:["Choose one readable project folder, not a drive or file.","یک پوشهٔ پروژه انتخاب کنید. انتخاب فایل یا کل درایو ممکن نیست."],
  config:["Check the project's vibelint.toml settings.","تنظیمات فایل vibelint.toml پروژه را بررسی کنید."],
  save:["Could not save or find the local report.","ذخیره یا پیدا کردن گزارش محلی ممکن نشد."],
  empty:["No supported source files found. Choose another folder.","فایل قابل تحلیلی پیدا نشد. پوشهٔ دیگری را انتخاب کنید."],
  browser:["Open the report below in your browser.","فایل گزارش زیر را در مرورگر باز کنید."],
  scan:["Could not scan this project. Try another folder.","اسکن پروژه انجام نشد. پوشهٔ دیگری را امتحان کنید."]
};
function render(){
  document.documentElement.lang = fa ? "fa":"en";
  document.documentElement.dir = fa ? "rtl":"ltr";
  for(const lang of ["fa","en"]){
    $(lang).setAttribute("aria-pressed",String(lang===document.documentElement.lang));
    $(lang).disabled=busy;
  }
  $("title").textContent=t("Scan a project","اسکن پروژه");
  $("intro").textContent=t("Find unused code, duplicate logic and complex functions.","کدهای بلااستفاده، منطق تکراری و توابع پیچیده را پیدا کنید.");
  $("name").textContent=folder ? folder.split(/[\\/]/).filter(Boolean).pop() : t("Drop your project folder here","پوشهٔ پروژه را اینجا رها کنید");
  $("name").dir="auto";
  $("detail").dir=folder?"ltr":"auto";
  $("detail").textContent=folder || t("Or choose a folder on this computer","یا یک پوشه از کامپیوتر انتخاب کنید");
  $("pick").title=folder;
  $("browse").textContent=folder?t("Change folder","تغییر پوشه"):t("Choose folder","انتخاب پوشه");
  $("action").textContent=busy?t("Scanning…","در حال اسکن…"):result?t("Scan again","اسکن دوباره"):t("Scan project","اسکن پروژه");
  $("pick").disabled=busy;
  $("go").disabled=busy||!folder;
  $("go").classList.toggle("busy",busy);
  $("privacy").textContent=t("Scans run offline. Your report opens in your browser.","اسکن آفلاین است. گزارش در مرورگر شما باز می‌شود.");
  const n = x=> x.toLocaleString(fa?"fa-IR":"en");
  let message="";
  if(result){
    message=t(`${n(result.analyzed)} files analyzed · ${n(result.findings)} findings`,`${n(result.analyzed)} فایل بررسی شد · ${n(result.findings)} یافته`);
    if(result.failed)message+=t(` · ${n(result.failed)} failed`,` · ${n(result.failed)} فایل ناموفق`);
  }
  $("status").textContent=error?t(...(errors[error]||errors.scan)):message;
  $("status").classList.toggle("error",!!error);
  $("again").hidden=!result;
  $("again").textContent=t("Open dashboard","باز کردن داشبورد");
  $("path").textContent=result?.report||"";
}
function select(paths){
  if(busy)return;
  result=null;
  folder=paths.length===1?paths[0]:"";
  error=folder?null:"folder";
  render();
}
for(const lang of ["fa","en"]) $(lang).onclick=()=>{
  fa=lang==="fa";
  try {localStorage.setItem("language",lang);} catch {}
  render();
};
$("pick").onclick=async()=>{
  try {const path=await api.core.invoke("choose");if(path)select([path]);}
  catch {error="folder";render();}
};
$("go").onclick=async()=>{
  if(busy||!folder)return;
  busy=true;error=result=null;render();
  try {
    result=await api.core.invoke("analyze",{folder,fa});
    if(!result.opened)error="browser";
  } catch(e){error=String(e);}
  finally {busy=false;render();}
};
$("again").onclick=async()=>{
  try {await api.core.invoke("reopen");error=null;}catch{error="browser";}
  render();
};
render();
if(api)api.webview.getCurrentWebview().onDragDropEvent(({payload})=>{
  $("pick").classList.toggle("over",!busy&&["enter","over"].includes(payload.type));
  if(payload.type==="drop")select(payload.paths);
});
