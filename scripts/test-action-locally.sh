#!/usr/bin/env bash
# Run the GitHub Action logic locally against this repository with a locally
# built VibeLint binary. Useful before release assets exist.
#
# Usage:
#   cargo build --release --locked
#   scripts/test-action-locally.sh [path] [mode] [KEY=VALUE ...]
#
# Example:
#   scripts/test-action-locally.sh . scan INPUT_FAIL_ON=medium INPUT_ROAST=true
set -euo pipefail
ROOT="$(cd -- "$(dirname "$0")/.." && pwd -P)"
BIN="${VIBELINT_BIN:-$ROOT/target/release/vibelint}"
if [ ! -x "$BIN" ]; then
  echo "VibeLint binary not found at $BIN. Run: cargo build --release --locked (or set VIBELINT_BIN)." >&2
  exit 2
fi
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
export GITHUB_WORKSPACE="${WORKSPACE:-$ROOT}"
export RUNNER_TEMP="$TMP/runner"
export RUNNER_OS=Linux
export RUNNER_ARCH=X64
export GITHUB_OUTPUT="$TMP/github-output.txt"
export GITHUB_STEP_SUMMARY="$TMP/summary.md"
: >"$GITHUB_OUTPUT"
: >"$GITHUB_STEP_SUMMARY"
export INPUT_VIBELINT_BIN="$BIN"
export INPUT_UPLOAD_ARTIFACT=false
export INPUT_PATH="${1:-.}"
export INPUT_MODE="${2:-scan}"
if [ "$#" -gt 2 ]; then shift 2; else shift "$#"; fi
for kv in "$@"; do
  case "$kv" in
    *=*) export "$kv" ;;
    *) echo "ignoring malformed override '$kv' (expected KEY=VALUE)" >&2 ;;
  esac
done
mkdir -p "$RUNNER_TEMP"
set +e
bash "$ROOT/scripts/action-run.sh"
code=$?
set -e
echo "--- exit code: $code"
echo "--- outputs"
cat "$GITHUB_OUTPUT"
echo "--- job summary"
cat "$GITHUB_STEP_SUMMARY"
exit "$code"
