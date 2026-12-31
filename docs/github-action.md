# VibeLint GitHub Action

The official composite action runs VibeLint on pushes and pull requests in `scan`, `diff` or `compare` mode, publishes a job summary and machine-readable outputs, enforces optional findings and health-score gates, and can upload a report artifact (HTML, Markdown, JSON, SARIF or text) or comment on a pull request. `compare` mode compares two folders or archives without Git history; `format: sarif` writes a SARIF 2.1.0 report that an optional step can upload to GitHub code scanning.

`action.yml` lives at the repository root. The implementation is in `scripts/action-run.sh` (Bash) and calls the real VibeLint binary.

## Supported runners

- **Supported:** `ubuntu-latest` (Linux x86_64), tested locally with the same Bash script and binary.
- **Not supported:** Windows and macOS runners. The action fails immediately with an explicit `unsupported runner OS/architecture` error instead of pretending to work.

The action has not been executed on GitHub-hosted infrastructure from the development environment used for this release; see "Verification status" below.

## Quick start

```yaml
name: VibeLint

on:
  pull_request:
  push:
    branches: [main]

permissions:
  contents: read

jobs:
  analyze:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
        with:
          fetch-depth: 0

      - uses: zyron-orion/VibeLint@v0.5.0
        with:
          path: .
          mode: diff
          fail-on: high
          roast: false
```

The action downloads `vibelint-Linux-X64` and `SHA256SUMS` for the `version` input (default `v0.5.0`), verifies the SHA-256 checksum and refuses to run an unverified binary. Until the `v0.5.0` release assets are published, use the `vibelint-bin` input with a locally built binary (see "Local development and testing").

## Inputs

| Input | Default | Description |
| --- | --- | --- |
| `path` | `.` | Folder to analyze, relative to the repository root. `scan` and `diff` require a directory; `compare` accepts a directory or a supported archive. Absolute paths, `..`, control characters and paths escaping the workspace are rejected. |
| `mode` | `scan` | `scan` analyzes the working tree; `diff` compares it with a base Git revision; `compare` compares `base-path` with `path` without requiring Git history. |
| `base` | empty | Base revision for `diff`. Must be a local commit, branch or tag name (validated: no spaces, no leading dash). Empty auto-detection: `origin/<base_ref>` on `pull_request`, the pushed `before` commit on `push` when available, otherwise `HEAD~1` or `HEAD`. |
| `base-path` | empty | Earlier folder or supported archive for `compare` mode, relative to the repository root. The current snapshot is `path`. Required in `compare` mode and ignored in `scan` and `diff` modes. |
| `fail-on` | `off` | `off`, `low`, `medium` or `high`. Exit 1 when a visible finding meets the threshold. In `diff` and `compare` modes only `introduced` findings are gated. |
| `min-health-score` | empty | Integer 0 to 100. Fails when the health score is lower, or when the project has insufficient data (the score cannot be verified). In `compare` mode the score is the current snapshot (`path`). |
| `roast` | `false` | Adds the offline roast message to reports. |
| `lang` | `en` | `en` or `fa` for roast/report text. |
| `format` | `html` | Report format: `html`, `markdown`, `json`, `sarif`, `text`, `compact` or `prompt`. |
| `upload-artifact` | `true` | Upload the generated report as the `vibelint-report` artifact. |
| `pr-comment` | `false` | Post or update a pull request comment with the result. Requires `pull-requests: write` on the job. |
| `version` | `v0.5.0` | Release tag to download. Ignored when `vibelint-bin` is set. |
| `vibelint-bin` | empty | Path to an existing executable. Skips download and checksum verification; intended for local testing before release assets exist. |

## Outputs

| Output | Meaning |
| --- | --- |
| `health-score` | Health score 0 to 100, or empty when the analysis has insufficient data. |
| `grade` | `A+` to `F`, or `n/a`. |
| `total-findings` | Total findings in the report (includes resolved findings in diff and compare modes). |
| `introduced-findings` | Findings introduced relative to the base revision (`diff`) or to `base-path` (`compare`). |
| `dead-code-count` | `DEAD001` + `DEAD002`. |
| `duplicate-count` | `DUP001` groups. |
| `complexity-count` | `CPLX001`. |
| `analysis-status` | `complete`, `partial`, `insufficient` or `error`. |
| `report-path` | Workspace-relative path of the report (for example `.vibelint-action/vibelint-report.html`; in compare mode the report directory is at the workspace root). |

## Exit codes

| Code | Meaning |
| --- | --- |
| 0 | Analysis passed every configured gate. |
| 1 | A gate failed: findings met `fail-on` (in diff and compare modes only `introduced` findings count), the health score was below `min-health-score`, the score could not be verified because of insufficient data, or analysis was partial. |
| 2 | Invalid input (including a missing or unsafe `base-path`), unsupported runner, missing base revision or no Git worktree, checksum failure, or VibeLint fatal error. |
| 3 | Analysis was partial (some files failed). The usable report and outputs are still written, and the action fails. |

The action never silently passes a failed or partial analysis.

## Compare mode

`mode: compare` runs `vibelint compare <base-path> <path>` and needs no Git history. Both inputs may be a folder or a supported archive (ZIP/ZIP64, TAR, TAR.GZ/TGZ, TAR.XZ, TAR.BZ2, TAR.ZST, GZIP, 7Z), so a workflow can compare two committed snapshots or two build archives.

- `base-path` is required. Both inputs are resolved relative to the repository root; absolute paths, `..`, control characters, symlinks that resolve outside the workspace and missing targets are rejected before analysis.
- Reports and logs are written to `<workspace>/.vibelint-action/` in the repository root. `scan` and `diff` keep using `<path>/.vibelint-action/`.
- `fail-on` gates only findings whose status is `introduced`. Existing findings and findings that exist only in the base snapshot never trip the gate.
- The job summary lists mode, health score, analysis status, total and introduced findings, added, removed, changed and fixed counts, and category counts. Output names stay the same: `introduced-findings` counts findings new in the current snapshot, and `health-score` describes the current snapshot (`path`).
- Comparing the repository root with itself is allowed and emits a note that no changes are expected.
- A regular non-archive file passed as `path` or `base-path` is rejected by VibeLint with exit 2 and `analysis-status=error`.

```yaml
name: Compare snapshots
on: [pull_request]
permissions:
  contents: read
jobs:
  compare:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: zyron-orion/VibeLint@v0.5.0
        with:
          path: snapshots/current
          base-path: snapshots/base
          mode: compare
          fail-on: medium
          format: json
```

## SARIF output and GitHub code scanning (optional)

`format: sarif` works in every mode and writes `.vibelint-action/vibelint-report.sarif` (at the workspace root in compare mode). The report follows SARIF 2.1.0, is deterministic for the same input, uses the VibeLint rule IDs (`DEAD001` to `DEP002`) with `error`, `warning` and `note` levels, relative artifact URIs and stable partial fingerprints. In `diff` and `compare` modes each result carries `baselineState`: `new` for introduced, `unchanged` for existing and `absent` for resolved findings. Messages and properties never contain raw secret values or finding evidence. Gates, outputs and the job summary are still computed from the same internal JSON report, so they do not change when `format` is `sarif`.

VibeLint does not upload SARIF by itself. To send the report to GitHub code scanning, add an `upload-sarif` step (pin third-party actions to a commit SHA in production). Code scanning availability depends on the repository visibility and plan.

```yaml
name: VibeLint SARIF
on: [pull_request]
permissions:
  contents: read
  security-events: write
jobs:
  scan:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: zyron-orion/VibeLint@v0.5.0
        with:
          path: .
          mode: scan
          format: sarif
          fail-on: high
          upload-artifact: "false"
      - uses: github/codeql-action/upload-sarif@v3
        if: ${{ always() }}
        with:
          sarif_file: .vibelint-action/vibelint-report.sarif
          category: vibelint
```

- `security-events: write` is needed only by the job that uploads SARIF; the VibeLint step itself needs only `contents: read`.
- `if: ${{ always() }}` still uploads findings when `fail-on` makes the VibeLint step fail.
- SARIF is an additional output, not a replacement for the JSON, HTML or Markdown reports. Remove `upload-artifact: "false"` if you also want the SARIF file stored as the `vibelint-report` workflow artifact.
- `vibelint init --github-workflow` generates a starter scan workflow; add the `format: sarif` input and the upload step yourself when you want code scanning.

## Example workflows

### 1. Basic analysis on push

```yaml
name: VibeLint scan
on: [push]
permissions:
  contents: read
jobs:
  analyze:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: zyron-orion/VibeLint@v0.5.0
        with:
          path: .
          mode: scan
          format: html
```

### 2. Pull request diff analysis

```yaml
name: VibeLint PR
on: [pull_request]
permissions:
  contents: read
jobs:
  analyze:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
        with:
          fetch-depth: 0
      - uses: zyron-orion/VibeLint@v0.5.0
        with:
          mode: diff
          fail-on: medium
          format: markdown
```
`fetch-depth: 0` is required so `origin/<base_ref>` and a merge base exist locally. If history is shallow and no base is available, the action fails with an explicit message explaining `fetch-depth: 0` and the `base` input.

### 3. Health score quality gate

```yaml
name: Health gate
on: [pull_request]
permissions:
  contents: read
jobs:
  health:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
        with:
          fetch-depth: 0
      - uses: zyron-orion/VibeLint@v0.5.0
        id: vibelint
        with:
          mode: diff
          min-health-score: 85
          fail-on: high
      - run: echo "Health ${{ steps.vibelint.outputs.health-score }} (${{ steps.vibelint.outputs.grade }})"
```

### 4. HTML report artifact

```yaml
name: VibeLint report
on: [push]
permissions:
  contents: read
jobs:
  report:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: zyron-orion/VibeLint@v0.5.0
        with:
          format: html
          upload-artifact: "true"
```
The artifact name is `vibelint-report`; its path is `.vibelint-action/vibelint-report.html`.

### 5. Optional PR comment (explicit permission)

```yaml
name: VibeLint PR comment
on: [pull_request]
permissions:
  contents: read
  pull-requests: write
jobs:
  analyze:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
        with:
          fetch-depth: 0
      - uses: zyron-orion/VibeLint@v0.5.0
        with:
          mode: diff
          fail-on: high
          pr-comment: "true"
```
The comment is marked with `<!-- vibelint-action -->`; reruns update the same comment instead of posting duplicates. On forked pull requests GitHub gives the job a read-only token, so a failed comment is reported as a warning and does not change the analysis result. Comment text contains only numbers, enums and the validated base revision; repository-derived paths or messages are never embedded in comments or the job summary.

### 6. Snapshot compare with SARIF for code scanning

```yaml
name: VibeLint snapshot compare
on: [pull_request]
permissions:
  contents: read
  security-events: write
jobs:
  compare:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: zyron-orion/VibeLint@v0.5.0
        with:
          path: snapshots/current
          base-path: snapshots/base.zip
          mode: compare
          format: sarif
          fail-on: medium
      - uses: github/codeql-action/upload-sarif@v3
        if: ${{ always() }}
        with:
          sarif_file: .vibelint-action/vibelint-report.sarif
          category: vibelint-compare
```

Only findings introduced by the current snapshot fail the gate. Findings that already existed in `snapshots/base.zip` are reported with `baselineState: unchanged` and do not trip `fail-on`. Reports live in `.vibelint-action/` at the repository root, not inside `snapshots/current`.

## Security and reliability

- **Least privilege:** the action declares no permissions of its own. Workflows in this document use `contents: read`; `pull-requests: write` is required only when `pr-comment` is enabled.
- **No `pull_request_target`:** never used or recommended. The action runs in the pull request's own untrusted context.
- **No shell injection:** inputs are passed to the script as environment variables and quoted; GitHub expressions are never interpolated into shell source. `base`, `path` and `base-path` are validated. `base` is passed as a single argument and never to a shell.
- **Confined paths:** `path` and `base-path` must stay inside the repository workspace after symlink resolution. Absolute paths, `..`, control characters and symlinks escaping the workspace are rejected. Archives are signature-validated and extracted by VibeLint under its own limits, never by the shell.
- **Untrusted repository content:** scanned project code is only read as data by VibeLint; the action never executes it. Job summaries and PR comments contain numbers, enum tokens and the validated base revision only. Reports are escaped by VibeLint's own renderers.
- **Binary integrity:** downloaded binaries are verified against the release `SHA256SUMS`; a missing, malformed or mismatching checksum stops the run before anything executes.
- **Shallow clones and merge bases:** missing bases and shallow pull request clones fail with explicit `fetch-depth: 0` guidance. The action does not fetch history itself.
- **External actions:** the artifact upload step is pinned to the immutable commit `ea165f8d65b6e75b540449e92b4886f43607fa02` of `actions/upload-artifact` v4.6.2.
- **Workspace hygiene:** reports are written to `<path>/.vibelint-action/` in scan and diff modes, and to `<workspace>/.vibelint-action/` in compare mode. The script recreates that directory on every run.
- **Optional upload:** the action itself never uploads SARIF. Code-scanning upload happens only in a separate `upload-sarif` step that you add, with its own `security-events: write` permission.

## Local development and testing

Before the v0.5.0 tag exists, reference the action from a branch or a local checkout and pass a local binary. Keep the tool checkout outside the scanned `path` (here the project lives in `app/`):

```yaml
      - uses: actions/checkout@v4
      - uses: actions/checkout@v4
        with:
          repository: zyron-orion/VibeLint
          ref: main
          path: .vibelint-tool
      - run: cargo build --release --locked --manifest-path .vibelint-tool/Cargo.toml
      - uses: zyron-orion/VibeLint@main
        with:
          path: app
          vibelint-bin: .vibelint-tool/target/release/vibelint
          mode: diff
          fail-on: high
```

There is also a wrapper for running the action script directly on a workstation with a locally built binary:

```sh
cargo build --release --locked
scripts/test-action-locally.sh . scan INPUT_FAIL_ON=medium INPUT_ROAST=true
scripts/test-action-locally.sh . diff INPUT_BASE=HEAD INPUT_FORMAT=markdown
scripts/test-action-locally.sh snapshots/current compare INPUT_BASE_PATH=snapshots/base INPUT_FORMAT=sarif
```

`scripts/test-action-locally.sh` sets fake GitHub environment variables and prints the exit code, outputs and job summary the action would produce.

## Verification status

- `tests/github_action.rs` validates the `action.yml` contract and runs `scripts/action-run.sh` for: scan mode, markdown/JSON/SARIF formats, `fail-on` gating, `min-health-score` gating (including insufficient data), partial analysis (exit 3), roast/language inputs, diff mode with explicit base, push `before` auto-detection, missing base, missing Git worktree, pull request without a local base, invalid inputs and injection attempts, unsupported runners, hostile repository file names, a failing/forked PR comment (graceful warning), compare mode with folder and archive snapshots, introduced-only gating, a self-compare note, and `base-path` validation (missing, absolute, `..`, control characters, escaping symlinks, missing target, ignored in scan/diff).
- The Rust tests run on this machine's Git Bash with the real compiled binary; the same suite runs on Linux in CI once executed there.
- **Not verified here:** execution on GitHub-hosted runners, actual release asset download from GitHub Releases (the v0.5.0 release is not published), real PR comment creation against GitHub's API, the artifact upload step, and a real `upload-sarif` run against GitHub code scanning. SARIF output is validated locally by the Rust test suites and, for scan, diff, compare and readiness reports including waived and expired findings, against the official SARIF 2.1.0 JSON Schema.
