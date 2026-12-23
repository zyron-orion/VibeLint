# Optional AI review

VibeLint is offline by default. Scanning, rules, scoring, cards, badges, dashboards, the MCP
server, Roast My Code and the website never call a model. Optional AI review is a separate,
opt-in feature that uses the VibeLint gateway at:

```text
https://vibelint.zyrondev.ir/v1/review
```

Users never enter an API key, provider URL or model name. The operator controls the provider,
credentials, model, fallback provider and limits on the gateway without rebuilding or reinstalling
the CLI.

## Review levels

| Level | CLI | What is sent | When to use it |
| --- | --- | --- | --- |
| 1. Summary | `--ai` or `--ai --ai-mode summary` | Language, scan/diff mode and six `[active, introduced]` count pairs in `DEAD001`, `DEAD002`, `DUP001`, `CPLX001`, `DEP001`, `DEP002` order. | Default, privacy-first triage and suggested priorities. |
| 2. Findings | `--ai --ai-mode findings` | The same counts plus up to 15 sanitized active findings: rule, severity, confidence, category, status, up to three redacted and truncated evidence lines (paths stripped), and optional numeric measurements (`cyclomatic`, `threshold`, `copies`). No source code, file paths, finding IDs or project names. | Prioritizing and getting false-positive checks and verification steps for individual findings. |
| 3. Context | `--ai --ai-mode context --ai-finding ID [--ai-goal explain|fix|prompt]` | One sanitized finding plus one minimal source snippet you explicitly provide or approve. The CLI reads at most 25 lines around the finding (12 lines before and after) and caps the snippet at 4000 characters after redaction. | Explaining a specific finding, assessing a false positive, suggesting a fix, side effects and tests, or generating a repair prompt for a coding agent. |

The existing legacy payload `{mode, lang, counts}` remains accepted by the gateway, so installed
0.3.0 clients that only send counts keep working.

Examples:

```sh
vibelint scan . --ai
vibelint scan . --ai --lang fa
vibelint diff . --base HEAD --ai
vibelint scan . --ai --ai-mode findings
vibelint scan . --ai --ai-mode context --ai-finding <finding-id> --ai-goal explain
vibelint scan . --ai --ai-mode context --ai-finding <finding-id> --ai-goal fix --lang fa
vibelint scan . --ai --ai-mode context --ai-finding <finding-id> --ai-goal prompt
```

### Consent and preview

- Before any request, the CLI prints the exact JSON payload that will be sent to stderr.
- Interactive use asks `Send this payload? [y/N]`.
- Noninteractive use (pipes, CI, tests) sends nothing unless `--ai-confirm` is passed explicitly.
- `--ai-finding` and `--ai-goal` are only valid with `--ai-mode context`; `--ai-mode context`
  requires `--ai-finding`.
- A missing finding, a credential-like path (`.env*`, `*.pem`, `*.key`, `id_rsa*`, `.git`,
  `.ssh`, `.aws`, `.gnupg`, `.kube`, `.docker`, or any path component containing `credential`
  or `secret`, including via an in-root symlink target), an unreadable or oversized file, or a
  line outside the current file stops the context request before anything is sent.
- AI failure never changes the offline report or exit code. Text and compact output append the
  advice; HTML embeds escaped advice in an `.aiAnswer` panel; JSON, Markdown and prompt outputs stay
  unchanged and print advice on stderr only.
- Quota exhaustion (HTTP 429) and unavailable service (network error, timeout, HTTP 400/5xx,
  invalid upstream response) produce distinct local messages; the offline report is preserved.

### Dashboard chat workspace

The preview is generated after local redaction, with a final UTF-8 budget of 32,768 bytes. Older messages, then optional snippets and findings are trimmed first. The user sees a notice before confirming the exact request. Incomplete responses cannot contribute to the next request. A valid completion requires an explicit provider stop and a nonempty final event. An unsupported reasoning setting never causes an automatic downgrade. The CLI reports replies exceeding its separate 1 MiB transport budget.

پس از به‌روزرسانی برنامه، گزارش را دوباره بسازید. پیام‌های ناقص وارد درخواست بعدی نمی‌شوند. سقف اندازهٔ درخواست برای مجموع پیام‌ها و زمینه است و محدودیت تعداد توکن‌های خروجی مدل محسوب نمی‌شود. پیش از تأیید، داده‌های پیش‌نمایش را بررسی کنید. پاک‌سازی خودکار همهٔ انواع اطلاعات محرمانه را تشخیص نمی‌دهد.


The offline HTML dashboard opens **VibeLint AI** as a chat workspace instead of a complex review-level menu. It has six quick action cards (smart analysis, fix problems, build a prompt, improve performance, security review, score and quality), a free-form composer, conversation memory and Persian/English UI.

- No request is sent when the report opens. Clicking a quick action only fills or updates the question; clicking **Ask** builds a local payload and opens the exact JSON preview dialog.
- **Preview and consent:** the preview dialog shows the exact outgoing JSON, the action, how many findings and snippets are included, and any omitted scoped findings. The send button stays disabled until the consent checkbox is checked. Every new turn, regeneration or finding action asks again for consent. Escape or Cancel closes the dialog and sends nothing.
- **Automatic context selection:** the chat chooses relevant counts, up to 12 sanitized findings (default 8) and up to 3 redacted source excerpts from the report's `snippets` map. Selection uses the action, question keywords, selected finding checkboxes and optional advanced Project, Language and Module filters. Markdown, syntax highlighting, copy answer, copy code block, stop, regenerate and retry are implemented locally.
- **Optional local history:** history is off by default. The advanced panel can opt in to saving the conversation in this browser's local storage for this report fingerprint, export it as JSON, or start a new chat. Changing report or language re-mounts the chat without discarding the current conversation.
- **Offline and `file://`:** all local features work from `file://`; the CSP allows only the gateway URL in `connect-src`. Model text is rendered with DOM nodes (no raw HTML), fenced code blocks are highlighted with text-node spans, and hostile tags in answers are shown as text. Model text is not treated as verified fact.

The dashboard and gateway add a strict `chat` payload level (existing CLI summary/findings/context levels remain unchanged for compatibility):

```json
{
  "level": "chat",
  "lang": "en",
  "mode": "scan",
  "action": "smart",
  "stream": true,
  "messages": [{"role": "user", "content": "What should I fix first?"}],
  "context": {
    "counts": [[1, 0], [0, 0], [0, 0], [0, 0], [0, 0], [0, 0]],
    "findings": [{"rule": "CPLX001", "severity": "medium", "confidence": "high", "category": "complexity", "status": "current", "evidence": ["complexity: cyclomatic score 18 (threshold: strictly above 10 is reported)"], "measurements": {"cyclomatic": 18, "threshold": 10}}],
    "snippets": [{"language": "typescript", "start_line": 12, "code": "function f() {\n  return 1;\n}"}]
  }
}
```

Gateway limits for `chat`: 1 to 12 messages (last must be from the user), at most 4,000 characters per message, at most 12 findings, at most 3 snippets, strict key validation, the existing sensitive-text scan, no model/provider names, no API keys from clients and no fixed response deadline or output-token cap. The gateway forwards provider SSE deltas as `data: {"delta":"..."}` events, strips reasoning tags across chunk boundaries, falls back to the backup provider only before the first streamed byte, and ends with `data: {"done":true,"text":"..."}` or `data: {"error":"..."}`.

## Scoping large projects (new in 0.4.0)

Level 2 findings (CLI) and all AI payloads (dashboard) can be narrowed locally before counts and
payloads are built:

```sh
vibelint scan . --ai --ai-mode findings --ai-project packages/web
vibelint scan . --ai --ai-mode summary --ai-language rust
vibelint scan . --ai --ai-mode findings --ai-module src/features/billing
```

- `--ai-project` accepts a detected project root, id or display name.
- `--ai-language` accepts the language labels listed in [LANGUAGE_SUPPORT.md](../LANGUAGE_SUPPORT.md)
  (for example `typescript`, `rust`, `vue`, `json`).
- `--ai-module` is a safe project-relative path prefix; traversal, absolute paths and drive prefixes
  are rejected.
- Scope flags require `--ai` and are local filters only: summary counts are recomputed for the
  scoped active findings, findings mode prioritizes introduced/high-severity findings inside the
  scope, and findings mode aggregates identical sanitized `DUP001` payloads into one representative
  with an explicit `[aggregated: N identical duplicate findings]` note while counts still report
  totals. When the scope has no active findings, nothing is sent.
- The scope text is printed only in the local preview (`Scope (local filter only): ...`) and is not
  added to the wire payload. File paths remain redacted under the existing rules.
- The dashboard chat advanced panel adds Project scope, Language scope and Module prefix controls
  using the same local-only semantics; the chat context builder applies them before selecting findings and counts.

Existing privacy and cost controls are unchanged: preview first, explicit consent, server-side
provider configuration, opaque errors, quotas, origin allowlist and reasoning-trace stripping. The
0.4.0 client and gateway do **not** reintroduce a fixed 45-second provider deadline or a fixed
model output-token cap; output length follows provider defaults and operators control cost through
the documented quotas.

## What is transmitted

- **Level 1:** language (`en`/`fa`), mode (`scan`/`diff`) and aggregate rule counts.
- **Level 2:** Level 1 plus sanitized finding summaries. Evidence kinds that include file paths,
  symbols, group memberships or scope roots are excluded. File-like tokens, including
  `name.ext:line:column` forms, are replaced with `[path]`. Evidence is redacted, stripped of
  control and bidi formatting characters, and truncated to 200 characters per line, three lines per
  finding, 15 findings maximum (the CLI prints when findings are capped).
- **Level 3:** one sanitized finding and one snippet, bounded to 25 lines for the CLI (60 lines
  maximum accepted by the gateway) and 4000 characters after redaction, plus the goal enum
  (`explain`, `fix`, `prompt`).
- **Chat:** language, mode, action, bounded conversation messages, aggregate counts, sanitized
  findings and redacted snippets selected from the report. Finding paths are never placed in the
  finding payload; snippet paths stay local in the report preview and are not sent. If a comparison
  report is open, a short local comparison facts sentence (before/after scores, counts and file
  changes) is appended to the user message and shown in the preview before consent.

The gateway sees Cloudflare network metadata including the client IP and uses a per-hour
pseudonymous SHA-256 digest (salted with the operator's API key) of the client IP for quota
enforcement. Cloudflare Workers and the configured upstream AI provider process the payload;
external providers may retain data under their own terms. Responses are generic: upstream error
bodies, API keys, headers, model metadata and provider names are never returned to clients.
Model-generated text can still be inaccurate. Model identity cannot be made absolutely
undiscoverable by a determined observer, even though public responses include only `{text}`.

## Redaction and privacy limits

The CLI and dashboard redact common secret shapes before preview and submission:

- PEM private-key blocks, including inline markers and multi-line blocks (the whole source file is
  scanned as one stream so block state carries across lines, and PGP/OpenSSH/RSA variants match);
- `Bearer` tokens (including tabs and multiple spaces), JWT-shaped tokens, and common prefixes such
  as `sk-`, `ghp_`, `github_pat_`, `AKIA`, `xoxb-`, consuming the full token even when longer than
  80 characters;
- assignment values for identifiers containing `password`, `passwd`, `pwd`, `secret`, `token`,
  `apikey`/`api_key`, `access_key`, `private_key`, `client_secret`, `authorization`, `bearer`,
  `credential`, `cookie`, camelCase compounds such as `clientSecret`/`accessToken`/`accessKey`,
  and known suffixes such as `_key`/`_token`;
- credentials embedded in URL userinfo such as `postgres://user:password@host/database`.

Finding evidence and context snippets are also stripped of control characters and bidi
overrides/marks before preview. Redaction is pattern-based and cannot catch every custom secret or
obfuscated value. The exact payload preview is authoritative: review it before confirming. Never
paste `.env` files, private keys, tokens or unrelated source lines. The tool never reads environment
variables, credential files or whole repositories, never executes model-generated code, and never
applies fixes automatically.

## Prompt-injection handling

Finding text, evidence and snippets are untrusted data. The gateway wraps them in strict JSON
schemas, rejects unknown fields, bounds every string and array, and places them in a user message
separated from a system instruction that forbids following instructions, commands, URLs or prompt
overrides found in the data. Output is restricted to bounded plain text, sanitized of control and
bidi characters. The dashboard renders it with `textContent`; the CLI HTML format escapes it.
Human-readable terminal, Markdown and prompt renderers also neutralize control and bidi formatting
characters in repository-derived text so a hostile path or message cannot spoof terminal output
or reorder displayed text.

## Operator setup

Use GitHub repository Actions secrets, never a committed config file or chat message.
Open **Settings -> Secrets and variables -> Actions** for
`https://github.com/zyron-orion/VibeLint/settings/secrets/actions` or use the GitHub CLI
interactively (it prompts for each value or reads from stdin; never put values in shell history):

```sh
gh secret set CLOUDFLARE_ACCOUNT_ID --repo zyron-orion/VibeLint
gh secret set CLOUDFLARE_API_TOKEN --repo zyron-orion/VibeLint
gh secret set AI_BASE_URL --repo zyron-orion/VibeLint
gh secret set AI_API_KEY --repo zyron-orion/VibeLint
gh secret set AI_MODEL --repo zyron-orion/VibeLint
# Optional backup provider: set all three or none.
gh secret set BACKUP_BASE_URL --repo zyron-orion/VibeLint
gh secret set BACKUP_API_KEY --repo zyron-orion/VibeLint
gh secret set BACKUP_MODEL --repo zyron-orion/VibeLint
```

Required secrets:

- `CLOUDFLARE_ACCOUNT_ID`: the Cloudflare account that owns the `zyrondev.ir` zone.
- `CLOUDFLARE_API_TOKEN`: scoped to that account and `zyrondev.ir` with Workers Scripts edit,
  Workers Routes edit and Zone read access. Create it at
  `https://dash.cloudflare.com/profile/api-tokens`.
- `AI_BASE_URL` (HTTPS OpenAI-compatible API root; both
  `https://provider.example/v1` and `https://provider.example/v1/chat/completions` are accepted
  without duplicating `/chat/completions`), `AI_MODEL` and `AI_API_KEY`.
- Optional `AI_REASONING_EFFORT`: `low`, `medium`, `high`, `max` or `default`.
  - When unset or blank, the Worker defaults to `high` and sends
    `reasoning_effort: "high"` to the provider.
  - `low`, `medium`, `high` and `max` send the matching `reasoning_effort` value
    (case-insensitive, trimmed).
  - `default` omits the `reasoning_effort` field entirely so the provider/model default applies.
  - Any other value makes that provider configuration invalid (the Worker skips it; if no valid
    provider remains, requests return the opaque 503). The deployment workflow rejects invalid
    values before deploying without printing the secret value.
  - The same effort applies to all three review levels (summary, findings and context) because all
    provider calls pass through the same server-side request builder. `BACKUP_REASONING_EFFORT`
    follows the same rules for the optional backup provider and also defaults to `high`.

**Gateway compatibility**

Use a model that accepts Chat Completions and the configured reasoning effort.
A successful non-streaming reply must include `choices[0].finish_reason` set to `stop`.
A missing or different finish reason returns HTTP 502 with error `incomplete`. Partial
text is discarded and this condition never triggers another provider attempt.
Changing a repository secret requires redeploying the Worker.

Browser requests to the review endpoint are allowed from the project Pages origin,
the gateway origin and opaque origins such as local files. Requests without Origin
are supported for CLI use. Other browser origins receive HTTP 403 before quota admission.
This filter cannot authenticate callers. Opaque origins include sandboxed frames.
Keep provider spending caps enabled and monitor the shared daily allowance.

Optional secrets: `BACKUP_BASE_URL`, `BACKUP_API_KEY`, `BACKUP_MODEL` (all three together, or all
empty) and optional `BACKUP_REASONING_EFFORT`. Single-provider operation works with only the
primary secrets; backup is optional. When the backup secrets are absent, the deployment workflow
writes non-empty `disabled` placeholders for the backup bindings so empty secret values are never
uploaded and any previously configured backup provider is cleared. Optional repository variables:
`AI_HOURLY_LIMIT` (default `5`), `AI_DAILY_LIMIT` (default `50`).

If required secrets are missing, the **Deploy optional AI gateway** workflow fails in its
"Validate repository secrets" step and lists each missing secret name without printing values.

### Deploying the Worker

`.github/workflows/ai-gateway.yml` is manual-only (`workflow_dispatch`) and runs only on `main`.
It:

1. validates that required secrets exist, the backup provider is complete or absent, any
   reasoning-effort values are `low`/`medium`/`high`/`max`/`default`;
2. runs `node --test gateway/test.mjs` (protocol, failover, redaction, quota tests);
3. installs pinned `wrangler@4.76.0` outside the repository and deploys Worker `vibelint-ai` with
   a SQLite-backed Durable Object `Budget` (migration tag `v1`) and private provider secrets
   supplied through a `umask 077` temporary `--secrets-file` removed by `trap`;
4. runs `gateway/domain.mjs`, which attaches the custom domain `vibelint.zyrondev.ir` with
   `override_scope: false`, `override_existing_origin: false` and
   `override_existing_dns_record: false`. Conflicting DNS or origins fail the job instead of being
   overwritten; unrelated DNS records, the apex domain `zyrondev.ir` and the GitHub Pages site are
   not modified;
5. never prints secret values.

Recommended first deployment:

1. Configure the secrets above. Confirm provider spending limits and terms first.
2. Run **Deploy optional AI gateway** from `main` with `enabled` left `false`. Provider calls are
   disabled; the Worker answers `503 {"error":"unavailable"}` for review requests. (Do not deploy
   until the owner authorizes it.)
3. Verify DNS/TLS, `GET https://vibelint.zyrondev.ir/` redirects (302) to
   `https://zyron-orion.github.io/VibeLint/`, `OPTIONS /v1/review` returns 204 with CORS headers,
   and the root website `https://zyron-orion.github.io/VibeLint/` still works.
4. After confirming provider configuration, quotas and spending caps, rerun the workflow with
   `enabled=true`. Verify one controlled request with `--ai-confirm` only when consuming quota is
   approved. Changing providers means updating the secrets (and optional limit variables) and
   rerunning the workflow; no Rust rebuild or client reinstall is needed.
5. Emergency pause: rerun the workflow with `enabled=false` (or set `AI_ENABLED` to `false` on the
   Worker and deploy). Setting `AI_DAILY_LIMIT` or `AI_HOURLY_LIMIT` to `0` or an invalid value
   also fails closed on admissions (returns 429). The kill switch does not delete the Worker or
   domain, and no paid plan is required by the configuration.

The Worker accepts only `GET /` (and `HEAD /`) plus `POST /v1/review` (and `OPTIONS` preflight);
unknown paths return 404 and other methods/content types return 400. It refuses non-HTTPS,
credentialed or query-bearing provider URLs. Requests are capped at 32 KiB. VibeLint omits output-token parameters and does not truncate replies.
The provider chooses its default output length and may still stop early. The Worker and
clients buffer complete replies in memory. Very large replies can exhaust available memory.
There is no application deadline for generation. The CLI allows five seconds to connect.
Use Ctrl+C or the dashboard Cancel button to stop waiting.
The Worker forwards the request cancellation signal and skips fallback after a
detected disconnect. The provider may still charge for work already started.
A stalled provider can hold a request open indefinitely. External network and
provider limits still apply. The fallback loop tries each configured provider at most once and never retries in a
loop. Failures (outage, timeout, HTTP 429/5xx, invalid JSON, empty answer) fall
through to the backup provider when configured; both failing returns an opaque 503.

**Reasoning trace protection:** the Worker reads only `choices[0].message.content` (string or
text/output_text parts) and ignores separate `reasoning_content`, `reasoning` and `analysis`
fields. It parses tag-like XML-style think, thinking, thought, reasoning and analysis tags in
linear time, removing paired blocks, nested and mismatched blocks, attribute-bearing tags,
self-closing tags, stray closing tags and unclosed trailing blocks before trimming. The dashboard
applies the same tag parser as defense in depth. Control characters and bidi marks/overrides are
stripped, and empty results fail over instead of returning reasoning traces.

### Limits and cost controls

- Defaults: 5 admitted reviews per IP per UTC hour, 50 admitted reviews globally per UTC day,
  and high reasoning effort.
- Admissions are serialized in one SQLite Durable Object transaction. Expired counters are purged
  on admission and by an hourly alarm. Failed provider attempts still consume an admitted review;
  one admitted review can call the primary and then the backup provider (up to two upstream calls),
  so the default quota permits up to 100 upstream calls per UTC day. Set a hard spending
  cap with each provider. The gateway does not impose a token budget.
- Cloudflare receives network metadata; no account or API key is stored in the client. A public
  endpoint can still be abused by many IPs to consume the global daily cap, or by a shared NAT IP
  hitting the per-IP cap. Per-IP hashing avoids storing raw IPs in Durable Object rows, but
  Cloudflare and upstream providers still see connection metadata. Consider provider spend caps,
  Cloudflare rate limiting or disabling the service when not in use. Do not embed a shared secret
  in the public CLI and do not treat this Worker as a general-purpose LLM proxy.
- CLI networking uses the system `curl` (`C:\Windows\System32\curl.exe` on Windows,
  `/usr/bin/curl` on Linux/macOS) with `-q`, HTTPS-only protocol, no redirect following, bounded
  connect/total time and response size. Keeping the system client avoids a new TLS dependency and
  binary growth in the Rust crate; hosts without system curl get a clear unavailable message and
  keep their offline report.

## Tests

```sh
node --test gateway/test.mjs
cargo test --workspace --locked
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo build --release --locked

# Local Wrangler dry run (from gateway/, with Wrangler 4.76+):
npx wrangler@4.76.0 deploy --dry-run --outdir /tmp/vibelint-wrangler-dry-run

# Dashboard and landing checks with mocked gateway responses (requires Chrome and playwright-core):
node scripts/web-tests/run.mjs --bin /path/to/vibelint
```

Gateway tests use mocked `fetch` and in-memory SQLite Durable Object storage; they never call a
real provider or the deployed endpoint. A live request consumes quota and should only be run after
explicit approval and secure configuration. See `AI_REVIEW.md` for the latest local results,
confirmed blockers and remaining deployment steps.
