// Only bounded, numeric metrics can enter the provider prompt.
const rules = ["DEAD001", "DEAD002", "DUP001", "CPLX001", "DEP001", "DEP002"];
const headers = {
  "Content-Type": "application/json; charset=utf-8", "Cache-Control":"no-store",
  "Access-Control-Allow-Origin":"*", "Access-Control-Allow-Methods":"POST, OPTIONS",
  "Access-Control-Allow-Headers":"content-type", "X-Content-Type-Options":"nosniff",
};
const reply = (status, body) => new Response(JSON.stringify(body), {status, headers});
const unavailable = () => reply(503, {error:"unavailable"});
export function validate(data) {
  if (!data || !["fa","en"].includes(data.lang) || !["scan","diff"].includes(data.mode)) return null;
  if (Object.keys(data).length !== 3 || !Array.isArray(data.counts) || data.counts.length !== rules.length) return null;
  const counts = {};
  for (const [i,row] of data.counts.entries()) {
    if (!Array.isArray(row) || row.length !== 2 || !row.every(n=>Number.isSafeInteger(n)&&n>=0&&n<=1000000)) return null;
    if (row[1]>row[0] || (data.mode==="scan" && row[1])) return null;
    if (row[0]) counts[rules[i]] = {active:row[0],introduced:row[1]};
  }
  return Object.keys(counts).length ? {mode:data.mode,counts} : null;
}

async function limitedJSON(message, limit) {
  const reader = message.body.getReader();
  const buffer = new Uint8Array(limit);
  let used = 0;
  for (;;) {
    const {done,value} = await reader.read();
    if (done) return JSON.parse(new TextDecoder().decode(buffer.subarray(0,used)));
    if (used + value.length > limit) { await reader.cancel(); throw Error("size"); }
    buffer.set(value, used);
    used += value.length;
  }
}

function provider(env,prefix) {
  const base = env[prefix+"BASE_URL"], key=env[prefix+"API_KEY"], model=env[prefix+"MODEL"];
  if (!base || !key || !model) return null;
  const url = new URL(base);
  if (url.protocol !== "https:" || url.username || url.password || url.search || url.hash) return null;
  url.pathname=url.pathname.replace(/\/+$/,"");
  if (!url.pathname.endsWith("/chat/completions")) url.pathname=url.pathname.replace(/\/$/,"")+"/chat/completions";
  return {url,key,model};
}
async function review(config,lang,metrics,send) {
  const system = "You are VibeLint. Respond in "+(lang==="fa"?"natural Persian":"English")+
    ". Give a concise plain text remediation plan, at most three priorities. Use only supplied rule IDs and counts. Prioritize introduced findings. For each priority give a safe check for false positives, concrete fix and verification step. Never claim to see code or confirm bugs. No links, model names or provider details. DEAD001 unreachable modules, DEAD002 unused functions, DUP001 structural duplicate groups, CPLX001 high complexity, DEP001 dependency cycles, DEP002 unused direct npm dependencies.";
  const res=await send(config.url,{method:"POST",redirect:"manual",signal:AbortSignal.timeout(13500),
    headers:{Authorization:"Bearer "+config.key,"Content-Type":"application/json"},
    body:JSON.stringify({model:config.model,max_tokens:650,messages:[
      {role:"system",content:system},{role:"user",content:JSON.stringify(metrics)}]})});
  if (!res.ok) { await res.body?.cancel(); return null; }
  const answer=(await limitedJSON(res,65536))?.choices?.[0]?.message?.content;
  if (typeof answer!=="string" || !answer.trim() || answer.length>5000) return null;
  return answer.replace(/[\x00-\x09\x0b-\x1f\x7f-\x9f\u202a-\u202e]/g,"").trim();
}

// One serialized SQLite transaction per admission. Zero disables the service.
export class Budget {
  constructor(ctx,env) {
    this.env=env;
    this.store=ctx.storage;
    this.sql=this.store.sql;
    this.sql.exec("CREATE TABLE IF NOT EXISTS usage (id TEXT PRIMARY KEY,expires INTEGER,n INTEGER)");
  }
  async fetch(request) {
    const id = await request.text();
    const now=Date.now();
    const daily=Number(this.env.AI_DAILY_LIMIT || 50);
    const hourly=Number(this.env.AI_HOURLY_LIMIT || 5);
    const ok=this.store.transactionSync(()=>{
      this.sql.exec("DELETE FROM usage WHERE expires<=?",now);
      const limits=[["global",86400000,daily],[id,3600000,hourly]];
      for (const [name,,limit] of limits) {
        if (!Number.isSafeInteger(limit)||limit<1||[...this.sql.exec("SELECT n FROM usage WHERE id=?",name)][0]?.n>=limit) return false;
      }
      for (const [name,period] of limits) {
        this.sql.exec("INSERT INTO usage VALUES(?,?,1) ON CONFLICT(id) DO UPDATE SET n=n+1",name,(Math.floor(now/period)+1)*period);
      }
      return true;
    });
    if (ok && !(await this.store.getAlarm())) await this.store.setAlarm(now+3600000);
    return new Response(null,{status:ok?204:429});
  }
  async alarm(){
    this.sql.exec("DELETE FROM usage WHERE expires<=?",Date.now());
    if ([...this.sql.exec("SELECT 1 FROM usage LIMIT 1")].length) await this.store.setAlarm(Date.now()+3600000);
  }
}
export async function handle(req,env,send=fetch) {
  const path=new URL(req.url).pathname;
  if (path==="/" && req.method==="GET") return Response.redirect("https://zyron-orion.github.io/VibeLint/",302);
  if (path!=="/v1/review") return reply(404,{error:"not_found"});
  if (req.method==="OPTIONS") return new Response(null,{status:204,headers});
  if (req.method!=="POST" || req.headers.get("content-type")?.split(";")[0]!=="application/json") return reply(400,{error:"invalid"});
  if (env.AI_ENABLED!=="true") return unavailable();
  let data;
  try { data=await limitedJSON(req,512); } catch { return reply(400,{error:"invalid"}); }
  const metrics=validate(data);
  if (!metrics) return reply(400,{error:"invalid"});
  try {
    const ip=req.headers.get("CF-Connecting-IP");
    if (!ip || !env.AI_API_KEY) return unavailable();
    const digest=await crypto.subtle.digest("SHA-256",new TextEncoder().encode(env.AI_API_KEY+"|"+ip+"|"+Math.floor(Date.now()/3600000)));
    const stub=env.BUDGET.get(env.BUDGET.idFromName("global-v1"));
    const admission=await stub.fetch("https://internal/",{method:"POST",body:Array.from(new Uint8Array(digest)).join(".")});
    if (admission.status===429) return reply(429,{error:"limit"});
    if (!admission.ok) return unavailable();
    for(const prefix of ["AI_","BACKUP_"]) {
      try {
        const config=provider(env,prefix);
        if (!config) continue;
        const text=await review(config,data.lang,metrics,send);
        if (text) return reply(200,{text});
      } catch { /* Never forward upstream errors or credentials. */ }
    }
  } catch { return unavailable(); }
  return unavailable();
}
export default {fetch:(req,env)=>handle(req,env)};
