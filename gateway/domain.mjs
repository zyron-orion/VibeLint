// Unlike a non-interactive Wrangler routes deployment, never replace conflicting DNS.
const {CLOUDFLARE_ACCOUNT_ID:account,CLOUDFLARE_API_TOKEN:token}=process.env;
if (!account || !token) throw Error("Cloudflare credentials required");
const endpoint="https://api.cloudflare.com/client/v4/accounts/"+encodeURIComponent(account)+"/workers/scripts/vibelint-ai/domains/records";
const result=await fetch(endpoint,{method:"PUT",redirect:"error",
  headers:{Authorization:"Bearer "+token,"Content-Type":"application/json"},
  body:JSON.stringify({
    override_scope:false,override_existing_origin:false,override_existing_dns_record:false,
    origins:[{hostname:"vibelint.zyrondev.ir",zone_name:"zyrondev.ir"}]
  })
});
if (!result.ok || !(await result.json()).success) throw Error("Custom domain setup failed. Check zone access and existing DNS records. HTTP "+result.status);
console.log("Bound vibelint.zyrondev.ir");
