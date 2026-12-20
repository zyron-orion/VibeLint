# Local AI review

The gateway accepts bounded summary, finding and snippet requests. Only explicit user
submission sends a review. Inspect previews because automatic redaction can miss secrets.
The Worker filters reasoning fields and common tagged reasoning blocks. Literal checks
for the configured model identifier, upstream hostname and key supplement filtering.
Generated prose may still infer identities or include sensitive context.

The review endpoint is public. Browser origin checks reduce unsolicited browser traffic.
SQLite Durable Object quotas default to five admissions per IP per hour and fifty
globally per day. A configured backup can add one call per admission on provider failure.
These controls do not guarantee a maximum bill. Set an upstream hard spending cap.

Local checks on Linux passed 253 Rust tests and 26 gateway tests with simulated providers.
The gateway suite covers successful stop responses, truncated output, origin restrictions,
quota enforcement, fallback, reasoning options and literal identifier filtering.

No production deployment, live provider test, GitHub Actions run or cross-platform
release build was performed for this pass. Verify the selected upstream honors high
reasoning and returns a stop finish reason before enabling public use.

A local Miniflare Worker accepted a synthetic response after 97 seconds and rejected
a second request under a one-request test quota. The browser checks passed 172 assertions
using local HTTP and injected HTML for the two file-loading cases. Direct file navigation
remains unverified. Browser AI calls used mocked responses. The Worker forwards cancellation
when supported, but a disconnected client cannot guarantee upstream compute has stopped.
