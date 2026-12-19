import {test} from "node:test";
import assert from "node:assert/strict";
import {DatabaseSync} from "node:sqlite";
import {Budget,handle} from "./worker.mjs";
const payload={lang:"fa",mode:"diff",counts:[[2,1],[0,0],[0,0],[0,0],[0,0],[0,0]]};
function setup(){
 const env={AI_ENABLED:"true",AI_API_KEY:"dummy",AI_MODEL:"a",AI_BASE_URL:"https://primary.invalid/v1",BACKUP_BASE_URL:"https://backup.invalid/v1",BACKUP_MODEL:"b",BACKUP_API_KEY:"dummy2",AI_HOURLY_LIMIT:"1",AI_DAILY_LIMIT:"2"};
 const db=new DatabaseSync(":memory:");
 const storage={sql:{exec:(q,...args)=>db.prepare(q).all(...args)},transactionSync:f=>f(),getAlarm:()=>1};
 const budget=new Budget({storage},env);
 env.BUDGET={idFromName:x=>x,get:()=>({fetch:(u,o)=>budget.fetch(new Request(u,o))})};
 return env;
}
function req(data=payload,ip="192.0.2.1"){
 return new Request("https://vibelint.zyrondev.ir/v1/review",{method:"POST",headers:{"Content-Type":"application/json","CF-Connecting-IP":ip},body:JSON.stringify(data)});
}
const response=()=>Response.json({model:"hidden",choices:[{message:{content:"بررسی کنید"}}]});
test("failover and response redaction",async()=>{
 const calls=[];
 const result=await handle(req(),setup(),async (url,init)=>{
   calls.push([url.href,init.headers.Authorization]);
   return calls.length===1?new Response("internal",{status:503}):response();
 });
 assert.deepEqual(calls,[["https://primary.invalid/v1/chat/completions","Bearer dummy"],["https://backup.invalid/v1/chat/completions","Bearer dummy2"]]);
 assert.deepEqual(await result.json(),{text:"بررسی کنید"});
});
test("disabled and invalid input never reach provider",async()=>{
 const env=setup(); let calls=0;
 for (const data of [{...payload,path:"private"},{...payload,counts:[]},{...payload,lang:"x".repeat(600)},{...payload,counts:[[1,3],...payload.counts.slice(1)]}])
 assert.equal((await handle(req(data),env,()=>calls++)).status,400);
 env.AI_ENABLED="false";
 assert.equal((await handle(req(),env,()=>calls++)).status,503);
 assert.equal(calls,0);
});
test("IP and global caps",async()=>{
 const env=setup();
 const results=[];
 for (const ip of ["a","a","b","c"]) results.push((await handle(req(payload,ip),env,response)).status);
 assert.deepEqual(results,[200,429,200,429]);
});
test("both providers down",async()=>{
 const r=await handle(req(),setup(),()=>{throw Error("private")});
 assert.equal(r.status,503);assert.deepEqual(await r.json(),{error:"unavailable"});
});
