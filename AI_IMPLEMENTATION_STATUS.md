# Optional AI review for VibeLint 0.3.0

Local release candidate. The CLI and dashboard share a Worker endpoint. Offline reports
remain available without credentials. See [configuration](docs/ai.md) and [checks](AI_REVIEW.md).

Use the six repository secrets listed in the deployment workflow for one provider.
The reasoning setting defaults to high. Use default to omit the upstream field.
Deployment is manual. Confirm the existing domain binding and replace any exposed
credentials before deployment. Start with AI disabled and verify DNS, TLS, redirect,
preflight and the disabled response before any approved synthetic live test.
