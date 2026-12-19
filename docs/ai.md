# Optional AI review

The offline scanner still works without an account, curl, API key or server. The optional service requires the operator to provision the gateway. It suggests a review order, checks for false positives, and verification steps based on aggregate counts. It cannot verify bugs, inspect lines, run code, or modify files.

## Client

```sh
vibelint scan . --ai
vibelint diff . --base HEAD --ai --lang fa
vibelint scan . --format html -o report.html
```

Review the preview before confirming. For automation only, `--ai --ai-confirm` explicitly consents without a prompt. A noninteractive invocation without confirmation sends nothing. The optional CLI feature uses /usr/bin/curl or Windows System32 curl.exe. Text and compact outputs include advice, HTML embeds escaped text, and other formats keep their original schema with advice on stderr. The independent HTML panel sends only on pressing its send button. Switching language resets the panel. Failure or quota exhaustion preserves local findings and exit codes.

POST https://vibelint.zyrondev.ir/v1/review receives language, scan/diff mode, and six [active, introduced] count pairs in DEAD001, DEAD002, DUP001, CPLX001, DEP001, DEP002 order. No code, file names, paths, messages, repository identifiers or custom prompts are supported. Cloudflare receives network metadata including the client IP. The Worker uses an hourly pseudonymous identifier for quota enforcement. Expired counters are purged by the next admission or scheduled cleanup. External inference services may retain the aggregate information under their own terms. No raw upstream responses or credential values are returned. Model-generated text can still be inaccurate.

## Operator

Use GitHub repository Actions secrets, never a committed config file.

- CLOUDFLARE_ACCOUNT_ID and CLOUDFLARE_API_TOKEN scoped to the intended account and zyrondev.ir with Worker scripts edit, Worker routes edit and zone read access.
- AI_BASE_URL (HTTPS OpenAI-compatible API root including /v1 if required), AI_MODEL and AI_API_KEY.
- Optional BACKUP_BASE_URL, BACKUP_MODEL and BACKUP_API_KEY together. The fallback receives the same metrics on provider failure. Omit the backup if disclosure to a second provider is unacceptable.

Run **Deploy optional AI gateway** manually from main. Only enable online calls after setting provider spending limits and verifying both services' terms. Deployment uses a dedicated Worker named vibelint-ai, a SQLite Durable Object and a custom domain. Existing conflicting DNS records must be resolved separately. The apex and GitHub Pages site are unchanged. The root redirects to the project website. The POST endpoint is versioned independently of the CLI.

Change providers by editing the secrets and rerunning the workflow. For an immediate pause set AI_ENABLED to false on the Worker and deploy the settings. The next workflow run applies its own enabled switch. GitHub repository variables AI_HOURLY_LIMIT and AI_DAILY_LIMIT default to 5 per IP per UTC hour and 50 globally per UTC day. Limits count admitted reviews, including failures. One review can try two providers, each with a requested maximum of 650 output tokens. Limits are not a monetary guarantee. Public requests can consume the quota. Set hard caps with both providers and monitor Cloudflare usage.

Test with Node 24 using `node --test gateway/test.mjs`. A live test with `vibelint scan tests/fixtures/polyglot --ai` consumes a request.
