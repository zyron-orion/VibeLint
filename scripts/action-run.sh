#!/usr/bin/env bash
# Runs VibeLint inside the composite GitHub Action. Inputs arrive through
# environment variables (never interpolated into shell source) so repository
# content and user inputs are treated as data.
#
# Exit codes: 0 passed, 1 quality gate failed, 2 invalid input / fatal error,
# 3 partial analysis.
set -euo pipefail

clean_message() {
  local s="$*"
  s="${s//$'\r'/ }"
  s="${s//$'\n'/ }"
  printf '%s' "$s"
}
note() { printf '%s\n' "$(clean_message "$@")" >&2; }
warn() { printf '::warning::%s\n' "$(clean_message "$@")" >&2; }
die() {
  printf '::error::%s\n' "$(clean_message "$@")" >&2
  exit 2
}

# Fatal analysis error after inputs were accepted: still publish error outputs
# and a neutral job summary (never echo untrusted input into markdown).
analysis_error() {
  printf '::error::%s\n' "$(clean_message "$@")" >&2
  {
    echo "analysis-status=error"
    echo "report-path="
  } >>"${GITHUB_OUTPUT:-/dev/null}"
  if [ -n "${GITHUB_STEP_SUMMARY:-}" ]; then
    {
      echo "## VibeLint"
      echo ""
      echo "Analysis failed before a report could be produced. Check the action log for the exact error."
    } >>"$GITHUB_STEP_SUMMARY"
  fi
  exit 2
}

lower() { printf '%s' "$1" | tr '[:upper:]' '[:lower:]'; }

# ---------- Inputs ----------
INPUT_PATH="${INPUT_PATH:-.}"
INPUT_MODE="$(lower "${INPUT_MODE:-scan}")"
INPUT_BASE="${INPUT_BASE:-}"
INPUT_BASE_PATH="${INPUT_BASE_PATH:-}"
INPUT_FAIL_ON="$(lower "${INPUT_FAIL_ON:-off}")"
INPUT_MIN_HEALTH_SCORE="${INPUT_MIN_HEALTH_SCORE:-}"
INPUT_ROAST="$(lower "${INPUT_ROAST:-false}")"
INPUT_LANG="$(lower "${INPUT_LANG:-en}")"
INPUT_FORMAT="$(lower "${INPUT_FORMAT:-html}")"
INPUT_UPLOAD_ARTIFACT="$(lower "${INPUT_UPLOAD_ARTIFACT:-true}")"
INPUT_PR_COMMENT="$(lower "${INPUT_PR_COMMENT:-false}")"
INPUT_VIBELINT_BIN="${INPUT_VIBELINT_BIN:-}"
INPUT_VERSION="${INPUT_VERSION:-${INPUT_VIBELINT_VERSION:-v0.5.0}}"

[ -n "${GITHUB_WORKSPACE:-}" ] || die "GITHUB_WORKSPACE is not set; this script is meant to run inside GitHub Actions."
WORKSPACE="$GITHUB_WORKSPACE"
OUTPUT_FILE="${GITHUB_OUTPUT:-/dev/null}"
SUMMARY_FILE="${GITHUB_STEP_SUMMARY:-}"
PY=""
for candidate in python3 python py; do
  if command -v "$candidate" >/dev/null 2>&1 && "$candidate" -c 'import json' >/dev/null 2>&1; then
    PY="$candidate"
    break
  fi
done
[ -n "$PY" ] || die "python3 is required on the runner to parse the VibeLint JSON report."

case "${RUNNER_OS:-Linux}" in
  Linux) ;;
  *) die "unsupported runner OS '${RUNNER_OS:-unknown}'. This action supports ubuntu-latest (Linux x86_64) only." ;;
esac
ARCH_RAW="${RUNNER_ARCH:-$(uname -m 2>/dev/null || echo unknown)}"
case "$ARCH_RAW" in
  X64 | x86_64 | amd64) ;;
  *) die "unsupported runner architecture '${ARCH_RAW}'. This action supports Linux x86_64 runners only." ;;
esac

case "$INPUT_MODE" in scan | diff | compare) ;; *) die "invalid mode '${INPUT_MODE}'. Use scan, diff or compare." ;; esac
case "$INPUT_FAIL_ON" in off | low | medium | high) ;; *) die "invalid fail-on '${INPUT_FAIL_ON}'. Use off, low, medium or high." ;; esac
case "$INPUT_LANG" in en | fa) ;; *) die "invalid lang '${INPUT_LANG}'. Use en or fa." ;; esac
case "$INPUT_FORMAT" in html | markdown | json | sarif | text | compact | prompt) ;; *) die "invalid format '${INPUT_FORMAT}'. Use html, markdown, json, sarif, text, compact or prompt." ;; esac
case "$INPUT_ROAST" in true | false) ;; *) die "invalid roast '${INPUT_ROAST}'. Use true or false." ;; esac
case "$INPUT_PR_COMMENT" in true | false) ;; *) die "invalid pr-comment '${INPUT_PR_COMMENT}'. Use true or false." ;; esac
case "$INPUT_UPLOAD_ARTIFACT" in true | false) ;; *) die "invalid upload-artifact '${INPUT_UPLOAD_ARTIFACT}'. Use true or false." ;; esac
if [ -n "$INPUT_MIN_HEALTH_SCORE" ]; then
  [[ "$INPUT_MIN_HEALTH_SCORE" =~ ^[0-9]{1,3}$ ]] || die "invalid min-health-score '${INPUT_MIN_HEALTH_SCORE}'. Use an integer from 0 to 100."
  [ "$INPUT_MIN_HEALTH_SCORE" -le 100 ] || die "invalid min-health-score '${INPUT_MIN_HEALTH_SCORE}'. Use an integer from 0 to 100."
fi
if [ -n "$INPUT_BASE" ]; then
  if [ "${#INPUT_BASE}" -gt 200 ] || ! [[ "$INPUT_BASE" =~ ^[A-Za-z0-9][A-Za-z0-9._/~^@{}-]*$ ]]; then
    die "invalid base revision '${INPUT_BASE}'. Pass a local commit, branch or tag name without spaces or leading dashes."
  fi
fi

# ---------- Analysis path ----------
[ -d "$WORKSPACE" ] || die "workspace directory does not exist."
# Resolve through Python so the workspace and every input share one native path
# format on both Linux runners and Git Bash test hosts.
WORKSPACE_REAL="$("$PY" -c 'import os,sys; print(os.path.realpath(sys.argv[1]).replace(os.sep, "/"))' "$WORKSPACE")" ||
  die "workspace directory could not be resolved."

validate_relative_input() {
  local raw="$1" label="$2"
  case "$raw" in
    *$'\n'* | *$'\r'*) die "invalid ${label}: control characters are not allowed." ;;
    "") die "invalid ${label}: it must not be empty." ;;
    /* | [A-Za-z]:* | \\*) die "invalid ${label} '${raw}'. Pass a path relative to the repository root, for example '.' or 'packages/app'." ;;
  esac
  local old_ifs="$IFS"
  IFS='/'
  for part in $raw; do
    if [ "$part" = ".." ]; then
      IFS="$old_ifs"
      die "invalid ${label} '${raw}'. '..' is not allowed; pass a path inside the repository."
    fi
  done
  IFS="$old_ifs"
}

resolve_repo_path() {
  local raw="$1" label="$2" verdict
  validate_relative_input "$raw" "$label"
  verdict="$("$PY" - "$WORKSPACE_REAL" "$raw" <<'PY'
import os, sys
root = os.path.realpath(sys.argv[1])
target = os.path.realpath(os.path.join(root, sys.argv[2]))
try:
    inside = os.path.commonpath([root, target]) == root
except ValueError:
    inside = False
if not os.path.exists(target):
    print("missing")
elif not inside:
    print("outside")
else:
    print("ok\t" + target.replace(os.sep, "/"))
PY
)" || die "could not resolve ${label} '${raw}'."
  case "$verdict" in
    ok$'\t'*) printf '%s' "${verdict#ok$'\t'}" ;;
    missing) die "${label} '${raw}' does not exist in the repository." ;;
    *) die "${label} '${raw}' resolves outside the repository workspace." ;;
  esac
}

ANALYSIS_DIR="$(resolve_repo_path "$INPUT_PATH" "path")" || exit 2
BASE_PATH=""
if [ "$INPUT_MODE" = "compare" ]; then
  [ -n "$INPUT_BASE_PATH" ] || die "base-path is required in compare mode. Set it to an earlier folder or supported archive inside the repository."
  BASE_PATH="$(resolve_repo_path "$INPUT_BASE_PATH" "base-path")" || exit 2
  if [ "$BASE_PATH" = "$WORKSPACE_REAL" ] && [ "$ANALYSIS_DIR" = "$WORKSPACE_REAL" ]; then
    note "compare mode is comparing the repository with itself; no changes are expected."
  fi
else
  [ -d "$ANALYSIS_DIR" ] || die "path '${INPUT_PATH}' is not a directory. Scan and diff modes analyze directories; use compare mode for archives."
fi

# ---------- Resolve the VibeLint binary ----------
BIN_DIR="${RUNNER_TEMP:-/tmp}/vibelint-action-bin"
if [ -n "$INPUT_VIBELINT_BIN" ]; then
  [ -f "$INPUT_VIBELINT_BIN" ] || die "vibelint-bin '${INPUT_VIBELINT_BIN}' does not exist."
  [ -x "$INPUT_VIBELINT_BIN" ] || die "vibelint-bin '${INPUT_VIBELINT_BIN}' is not executable."
  BIN="$INPUT_VIBELINT_BIN"
  note "Using local VibeLint binary: $BIN"
else
  VERSION="$INPUT_VERSION"
  case "$VERSION" in v*) ;; *) VERSION="v$VERSION" ;; esac
  [[ "$VERSION" =~ ^v[0-9]+\.[0-9]+\.[0-9]+([-.][0-9A-Za-z.]+)?$ ]] || die "invalid version '${INPUT_VERSION}'. Use a release tag such as v0.5.0."
  ASSET="vibelint-Linux-X64"
  BASE_URL="https://github.com/zyron-orion/VibeLint/releases/download/${VERSION}"
  mkdir -p "$BIN_DIR" || die "could not create $BIN_DIR"
  note "Downloading SHA256SUMS for ${VERSION}"
  curl -fsSL --proto '=https' --proto-redir '=https' --retry 2 --connect-timeout 20 -o "$BIN_DIR/SHA256SUMS" "${BASE_URL}/SHA256SUMS" ||
    die "could not download SHA256SUMS for ${VERSION}. The release may not exist yet. For local testing before release assets exist, pass the vibelint-bin input with a locally built binary."
  EXPECTED="$(awk -v a="$ASSET" '$2 == a || $2 == "*" a { print $1; exit }' "$BIN_DIR/SHA256SUMS" | tr 'A-F' 'a-f')"
  [[ "$EXPECTED" =~ ^[0-9a-f]{64}$ ]] || die "SHA256SUMS for ${VERSION} has no valid checksum entry for ${ASSET}; refusing to run an unverified binary."
  note "Downloading ${ASSET}"
  curl -fsSL --proto '=https' --proto-redir '=https' --retry 2 --connect-timeout 20 -o "$BIN_DIR/$ASSET" "${BASE_URL}/${ASSET}" ||
    die "could not download ${ASSET} for ${VERSION}."
  ACTUAL="$(sha256sum "$BIN_DIR/$ASSET" | awk '{ print $1 }' | tr 'A-F' 'a-f')"
  [ "$ACTUAL" = "$EXPECTED" ] || die "checksum mismatch for ${ASSET}: expected ${EXPECTED}, got ${ACTUAL}. Refusing to run the binary."
  chmod 755 "$BIN_DIR/$ASSET"
  BIN="$BIN_DIR/$ASSET"
  note "Checksum verified for ${ASSET}"
fi

# ---------- Resolve base revision for diff mode ----------
BASE=""
if [ "$INPUT_MODE" = "diff" ]; then
  if ! git -C "$WORKSPACE_REAL" rev-parse --is-inside-work-tree >/dev/null 2>&1; then
    analysis_error "diff mode requires a local Git worktree; '${INPUT_PATH}' is not inside one. Run scan mode or check out the repository with actions/checkout."
  fi
  if [ -n "$INPUT_BASE" ]; then
    BASE="$INPUT_BASE"
  else
    SHALLOW="$(git -C "$WORKSPACE_REAL" rev-parse --is-shallow-repository 2>/dev/null || echo unknown)"
    if [ "${GITHUB_EVENT_NAME:-}" = "pull_request" ] && [ -n "${GITHUB_BASE_REF:-}" ]; then
      CANDIDATE="origin/${GITHUB_BASE_REF}"
      if git -C "$WORKSPACE_REAL" rev-parse --verify --quiet "${CANDIDATE}^{commit}" >/dev/null 2>&1; then
        BASE="$CANDIDATE"
      elif [ -n "${EVENT_BASE_SHA:-}" ] && [[ "$EVENT_BASE_SHA" =~ ^[0-9a-f]{40}$ ]] &&
        git -C "$WORKSPACE_REAL" rev-parse --verify --quiet "${EVENT_BASE_SHA}^{commit}" >/dev/null 2>&1; then
        BASE="$EVENT_BASE_SHA"
      else
        analysis_error "cannot resolve the pull request base branch 'origin/${GITHUB_BASE_REF}' in this clone (shallow=${SHALLOW}). Check out full history with actions/checkout and fetch-depth: 0, or pass the base input explicitly."
      fi
    elif [ "${GITHUB_EVENT_NAME:-}" = "push" ] && [ -n "${EVENT_BEFORE:-}" ] && [[ "$EVENT_BEFORE" =~ ^[0-9a-f]{40}$ ]] &&
      ! [[ "$EVENT_BEFORE" =~ ^0+$ ]] && git -C "$WORKSPACE_REAL" rev-parse --verify --quiet "${EVENT_BEFORE}^{commit}" >/dev/null 2>&1; then
      BASE="$EVENT_BEFORE"
    elif git -C "$WORKSPACE_REAL" rev-parse --verify --quiet "HEAD~1^{commit}" >/dev/null 2>&1; then
      BASE="HEAD~1"
    else
      note "No base revision could be derived; comparing the working tree with HEAD."
      BASE="HEAD"
    fi
  fi
  if ! git -C "$WORKSPACE_REAL" rev-parse --verify --quiet "${BASE}^{commit}" >/dev/null 2>&1; then
    SHALLOW="$(git -C "$WORKSPACE_REAL" rev-parse --is-shallow-repository 2>/dev/null || echo unknown)"
    analysis_error "base revision '${BASE}' is not available in this local clone (shallow=${SHALLOW}). Check out full history (fetch-depth: 0) or pass an existing local revision through the base input."
  fi
  if [ "${GITHUB_EVENT_NAME:-}" = "pull_request" ] && [ "$(git -C "$WORKSPACE_REAL" rev-parse --is-shallow-repository 2>/dev/null || echo false)" = "true" ]; then
    if ! git -C "$WORKSPACE_REAL" merge-base "$BASE" HEAD >/dev/null 2>&1; then
      analysis_error "no merge base between the base revision and HEAD because the clone is shallow. Use actions/checkout with fetch-depth: 0 for pull_request diff analysis."
    fi
  fi
  note "Diff base revision: ${BASE}"
fi

# ---------- Reports ----------
if [ "$INPUT_MODE" = "compare" ]; then
  REPORT_DIR="${WORKSPACE_REAL}/.vibelint-action"
else
  REPORT_DIR="${ANALYSIS_DIR}/.vibelint-action"
fi
rm -rf -- "$REPORT_DIR"
mkdir -p -- "$REPORT_DIR"
JSON_REPORT="${REPORT_DIR}/vibelint-result.json"
case "$INPUT_FORMAT" in
  html) EXT="html" ;;
  markdown) EXT="md" ;;
  json) EXT="json" ;;
  sarif) EXT="sarif" ;;
  *) EXT="txt" ;;
esac
REPORT_FILE="${REPORT_DIR}/vibelint-report.${EXT}"

run_vibelint() {
  # run_vibelint FORMAT OUTPUT EXTRA_ARGS...
  local format="$1" out="$2"
  shift 2
  local args=()
  if [ "$INPUT_MODE" = "compare" ]; then
    args=(compare "$BASE_PATH" "$ANALYSIS_DIR")
  elif [ "$INPUT_MODE" = "diff" ]; then
    args=(diff "$ANALYSIS_DIR" --base "$BASE")
  else
    args=(scan "$ANALYSIS_DIR")
  fi
  args+=(--format "$format" -o "$out" --lang "$INPUT_LANG" "$@")
  [ "$INPUT_ROAST" = "true" ] && args+=(--roast)
  "$BIN" "${args[@]}"
}

set +e
run_vibelint json "$JSON_REPORT" --fail-on "$INPUT_FAIL_ON" >"${REPORT_DIR}/vibelint-stdout.log" 2>"${REPORT_DIR}/vibelint-stderr.log"
VCODE=$?
set -e

if [ "$VCODE" -eq 2 ] || [ ! -s "$JSON_REPORT" ]; then
  note "VibeLint failed with exit code ${VCODE}:"
  sed 's/^/  /' "${REPORT_DIR}/vibelint-stderr.log" >&2 || true
  {
    echo "analysis-status=error"
    echo "report-path="
  } >>"$OUTPUT_FILE"
  if [ -n "$SUMMARY_FILE" ]; then
    {
      echo "## VibeLint"
      echo ""
      echo "Analysis failed with exit code 2 (invalid input, missing base revision or configuration error). No report was produced."
      echo ""
      echo "Check the action log for the exact error; common causes are a shallow clone in diff mode, a missing configuration file, or an invalid path."
    } >>"$SUMMARY_FILE"
  fi
  exit 2
fi

if [ "$INPUT_FORMAT" = "json" ]; then
  cp -- "$JSON_REPORT" "$REPORT_FILE"
else
  set +e
  run_vibelint "$INPUT_FORMAT" "$REPORT_FILE" --fail-on off >"${REPORT_DIR}/vibelint-render-stdout.log" 2>"${REPORT_DIR}/vibelint-render-stderr.log"
  RCODE=$?
  set -e
  if [ "$RCODE" -eq 2 ] || [ ! -s "$REPORT_FILE" ]; then
    note "VibeLint could not render the ${INPUT_FORMAT} report (exit ${RCODE}):"
    sed 's/^/  /' "${REPORT_DIR}/vibelint-render-stderr.log" >&2 || true
    REPORT_FILE="$JSON_REPORT"
    EXT="json"
  fi
fi

# ---------- Parse JSON report and write outputs ----------
export VIBELINT_JSON="$JSON_REPORT"
export VIBELINT_OUTPUT="$OUTPUT_FILE"
export VIBELINT_MIN_HEALTH="$INPUT_MIN_HEALTH_SCORE"
export VIBELINT_VCODE="$VCODE"
export VIBELINT_FAIL_ON="$INPUT_FAIL_ON"
export VIBELINT_REPORT_REL="${REPORT_FILE#"$WORKSPACE_REAL"/}"
export VIBELINT_MODE="$INPUT_MODE"
export VIBELINT_BASE="$BASE"
export VIBELINT_FORMAT="$INPUT_FORMAT"
export VIBELINT_ROAST="$INPUT_ROAST"
export VIBELINT_LANG="$INPUT_LANG"
export VIBELINT_SUMMARY="${SUMMARY_FILE:-}"
COMMENT_FILE="${RUNNER_TEMP:-/tmp}/vibelint-action-comment.md"
rm -f -- "$COMMENT_FILE"
export VIBELINT_COMMENT_FILE="$COMMENT_FILE"

set +e
"$PY" - <<'PY'
import json, os, sys

with open(os.environ["VIBELINT_JSON"], "r", encoding="utf-8") as fh:
    report = json.load(fh)

health = report.get("health") or {}
status_raw = health.get("status", "insufficient")
status = {"scored": "complete", "partial": "partial", "insufficient": "insufficient"}.get(status_raw, "insufficient")
score = health.get("score")
grade = health.get("grade") or "n/a"
inputs = health.get("inputs") or {}
by_rule = (report.get("summary") or {}).get("by_rule") or {}
summary = report.get("summary") or {}
total = int(summary.get("total", 0))
introduced = int(summary.get("introduced", 0))
dead = int(by_rule.get("DEAD001", 0)) + int(by_rule.get("DEAD002", 0))
dups = int(by_rule.get("DUP001", 0))
cplx = int(by_rule.get("CPLX001", 0))
deps = int(by_rule.get("DEP001", 0)) + int(by_rule.get("DEP002", 0))
vcode = int(os.environ.get("VIBELINT_VCODE", "0"))
min_health = os.environ.get("VIBELINT_MIN_HEALTH", "")

outputs = {
    "health-score": "" if score is None else str(score),
    "grade": str(grade),
    "total-findings": str(total),
    "introduced-findings": str(introduced),
    "dead-code-count": str(dead),
    "duplicate-count": str(dups),
    "complexity-count": str(cplx),
    "analysis-status": status,
    "report-path": os.environ.get("VIBELINT_REPORT_REL", ""),
}
with open(os.environ["VIBELINT_OUTPUT"], "a", encoding="utf-8") as out:
    for key, value in outputs.items():
        # Values are numeric, enum tokens, or a workspace-relative path.
        value = str(value).replace("\n", " ").replace("\r", " ")
        out.write(f"{key}={value}\n")

failures = []
if vcode == 1:
    failures.append(f"findings met the fail-on threshold ({os.environ.get('VIBELINT_FAIL_ON')})")
if vcode == 3:
    failures.append("analysis was partial; some files could not be analyzed (see the report diagnostics)")
if status == "partial" and vcode != 3:
    failures.append("analysis was partial; the health score is provisional")
if status == "insufficient" and vcode != 3:
    # Insufficient data is not a failed analysis by itself, but it must never pass a health gate silently.
    pass
if min_health != "":
    if score is None:
        failures.append(f"min-health-score {min_health} cannot be verified because the project has insufficient analyzable data")
    elif int(score) < int(min_health):
        failures.append(f"health score {score} is below min-health-score {min_health}")

mode = os.environ.get("VIBELINT_MODE", "scan")
base = os.environ.get("VIBELINT_BASE", "")
report_rel = os.environ.get("VIBELINT_REPORT_REL", "")
lines = []
lines.append("## VibeLint")
lines.append("")
if mode == "diff":
    lines.append(f"Mode: `diff` against `{base}`")
elif mode == "compare":
    lines.append("Mode: `compare` (earlier folder or archive against the current snapshot)")
else:
    lines.append("Mode: `scan`")
lines.append("")
lines.append("| Metric | Value |")
lines.append("| --- | --- |")
lines.append(f"| Health score | {'n/a (insufficient data)' if score is None else str(score) + '/100'} |")
lines.append(f"| Grade | {grade} |")
lines.append(f"| Analysis status | {status} |")
lines.append(f"| Total findings | {total} |")
if mode in ("diff", "compare"):
    lines.append(f"| Introduced findings | {introduced} |")
if mode == "compare":
    comparison = report.get("comparison") or {}
    lines.append(f"| Added files | {int(comparison.get('added_files', 0))} |")
    lines.append(f"| Removed files | {int(comparison.get('removed_files', 0))} |")
    lines.append(f"| Changed files | {int(comparison.get('changed_files', 0))} |")
    lines.append(f"| Fixed findings | {int(comparison.get('fixed_findings', 0))} |")
lines.append(f"| Dead code findings | {dead} |")
lines.append(f"| Duplicate groups | {dups} |")
lines.append(f"| Complex functions | {cplx} |")
lines.append(f"| Dependency issues | {deps} |")
lines.append(f"| Source files analyzed | {int(inputs.get('source_files', 0))} |")
lines.append("")
if failures:
    lines.append("**Result: failed**")
    for reason in failures:
        lines.append(f"- {reason}")
else:
    lines.append("**Result: passed**")
lines.append("")
if report_rel:
    lines.append(f"Report: `{report_rel}` (uploaded as the `vibelint-report` artifact when artifact upload is enabled).")
lines.append("")
lines.append("The health score is an indicator of the issues VibeLint can detect in the analyzed files, not a guarantee of correctness, security or performance.")
body = "\n".join(lines) + "\n"

summary_path = os.environ.get("VIBELINT_SUMMARY", "")
if summary_path:
    with open(summary_path, "a", encoding="utf-8") as sf:
        sf.write(body)

comment_path = os.environ.get("VIBELINT_COMMENT_FILE", "")
if comment_path:
    with open(comment_path, "w", encoding="utf-8") as cf:
        cf.write(body + "\n<!-- vibelint-action -->\n")

if failures:
    for reason in failures:
        print(f"::error::{reason}", file=sys.stderr)
    sys.exit(1)
if status == "insufficient":
    print("::notice::Health score is unavailable because the project has insufficient analyzable data; no health gate was configured.")
sys.exit(0)
PY
PARSE_CODE=$?
set -e

post_pr_comment() {
  local body_file="$1"
  [ "${GITHUB_EVENT_NAME:-}" = "pull_request" ] || {
    note "pr-comment is enabled but this is not a pull_request event; skipping the comment."
    return 0
  }
  if ! command -v gh >/dev/null 2>&1; then
    warn "gh CLI is not available on this runner; skipping PR comment."
    return 0
  fi
  if [ -z "${GITHUB_EVENT_PATH:-}" ] || [ ! -f "$GITHUB_EVENT_PATH" ]; then
    warn "GITHUB_EVENT_PATH is not available; skipping PR comment."
    return 0
  fi
  local pr
  pr="$("$PY" -c 'import json,os; d=json.load(open(os.environ["GITHUB_EVENT_PATH"], encoding="utf-8")); p=d.get("pull_request") or {}; print(p.get("number") or d.get("number") or "")' 2>/dev/null)" || pr=""
  if ! [[ "$pr" =~ ^[0-9]+$ ]]; then
    warn "could not determine the pull request number; skipping PR comment."
    return 0
  fi
  local repo="${GITHUB_REPOSITORY:-}"
  if [ -z "$repo" ]; then
    warn "GITHUB_REPOSITORY is not set; skipping PR comment."
    return 0
  fi
  local existing=""
  existing="$(gh api --paginate "repos/${repo}/issues/${pr}/comments" --jq '.[] | select(.user.login == "github-actions[bot]" and (.body | contains("<!-- vibelint-action -->"))) | .id' 2>/dev/null | head -n 1)" || existing=""
  if [ -n "$existing" ] && [[ "$existing" =~ ^[0-9]+$ ]]; then
    if gh api -X PATCH "repos/${repo}/issues/comments/${existing}" -F "body=@${body_file}" >/dev/null 2>&1; then
      note "Updated the existing VibeLint PR comment (${existing})."
    else
      warn "PR comment could not be updated (the token may lack pull-requests: write, which is expected for forked pull requests). Analysis results are unaffected."
    fi
  else
    if gh api -X POST "repos/${repo}/issues/${pr}/comments" -F "body=@${body_file}" >/dev/null 2>&1; then
      note "Posted a VibeLint PR comment."
    else
      warn "PR comment could not be posted (the token may lack pull-requests: write, which is expected for forked pull requests). Analysis results are unaffected."
    fi
  fi
}

if [ "$INPUT_PR_COMMENT" = "true" ] && [ -f "$COMMENT_FILE" ]; then
  post_pr_comment "$COMMENT_FILE" || warn "PR comment step was skipped after an unexpected error; analysis results are unaffected."
fi

# Preserve VibeLint's exit code meanings: 3 partial > 1 gate failure > 0.
if [ "$VCODE" -eq 3 ]; then
  exit 3
fi
if [ "$VCODE" -eq 1 ] || [ "$PARSE_CODE" -ne 0 ]; then
  exit 1
fi
exit 0
