#!/bin/sh
# VibeLint installer for Linux and macOS.
#
# Usage:
#   curl -fsSL https://raw.githubusercontent.com/zyron-orion/VibeLint/v0.3.0/install.sh | sh
#   sh install.sh --version v0.3.0 --dir "$HOME/.local/bin"
#
# Environment overrides (optional):
#   VIBELINT_VERSION              release tag to install, for example v0.3.0
#   VIBELINT_INSTALL_DIR          installation directory (default: $HOME/.local/bin)
#   VIBELINT_RELEASE_BASE_URL     base URL that directly contains the release
#                                 assets and SHA256SUMS (mirrors or local tests)
#   VIBELINT_OS / VIBELINT_ARCH   override platform detection (testing mirrors)
#   VIBELINT_LIBC                 "musl" or "gnu" preference on Linux x86_64
set -eu

REPO="zyron-orion/VibeLint"
DEFAULT_RELEASE="https://github.com/${REPO}/releases"
VERSION="${VIBELINT_VERSION:-}"
INSTALL_DIR="${VIBELINT_INSTALL_DIR:-${HOME:-}/.local/bin}"
BASE_OVERRIDE="${VIBELINT_RELEASE_BASE_URL:-}"
LIBC_PREF="${VIBELINT_LIBC:-}"
TMP_DIR=""

say() { printf '%s\n' "$*" >&2; }
fail() {
  printf 'error: %s\n' "$*" >&2
  exit 1
}

usage() {
  cat <<EOF
VibeLint installer for Linux and macOS

Usage: install.sh [options]

Options:
  --version TAG     Release tag to install (for example v0.3.0 or 0.3.0).
                    Default: the latest published release.
  --dir DIR         Installation directory. Default: \$HOME/.local/bin
  -h, --help        Show this help.

Environment:
  VIBELINT_VERSION, VIBELINT_INSTALL_DIR, VIBELINT_RELEASE_BASE_URL,
  VIBELINT_OS, VIBELINT_ARCH, VIBELINT_LIBC

What it does:
  1. Detects your operating system and CPU architecture.
  2. Downloads the matching official binary and SHA256SUMS from GitHub Releases.
  3. Verifies the SHA-256 checksum before touching the destination.
  4. Installs to the chosen directory without sudo and without editing shell
     startup files. If an existing installation cannot be replaced, it is kept.

Prefer not to pipe a script into a shell? Download and inspect first:
  curl -fsSLO https://raw.githubusercontent.com/${REPO}/v0.3.0/install.sh
  less install.sh
  sh install.sh --version v0.3.0

Uninstall:
  rm "\${VIBELINT_INSTALL_DIR:-\$HOME/.local/bin}/vibelint"
EOF
}

while [ $# -gt 0 ]; do
  case "$1" in
    --version)
      [ $# -ge 2 ] || fail "--version needs a value, for example --version v0.3.0"
      VERSION="$2"
      shift 2
      ;;
    --version=*)
      VERSION="${1#--version=}"
      shift
      ;;
    --dir)
      [ $# -ge 2 ] || fail "--dir needs a directory path"
      INSTALL_DIR="$2"
      shift 2
      ;;
    --dir=*)
      INSTALL_DIR="${1#--dir=}"
      shift
      ;;
    -h | --help)
      usage
      exit 0
      ;;
    *)
      fail "unknown option: $1 (run with --help for usage)"
      ;;
  esac
done

[ -n "$INSTALL_DIR" ] || fail "installation directory is empty; pass --dir DIR"
case "$INSTALL_DIR" in
  -*) fail "installation directory must not start with '-': $INSTALL_DIR" ;;
esac

OS_RAW="${VIBELINT_OS:-$(uname -s 2>/dev/null || true)}"
ARCH_RAW="${VIBELINT_ARCH:-$(uname -m 2>/dev/null || true)}"
OS_RAW_LOWER=$(printf '%s' "$OS_RAW" | tr '[:upper:]' '[:lower:]')
ARCH_RAW_LOWER=$(printf '%s' "$ARCH_RAW" | tr '[:upper:]' '[:lower:]')

case "$OS_RAW_LOWER" in
  linux) OS="linux" ;;
  darwin) OS="macos" ;;
  mingw* | msys* | cygwin* | windows* | windows_nt)
    fail "this installer is for Linux and macOS. On Windows run install.ps1 in PowerShell:
  irm https://raw.githubusercontent.com/${REPO}/v0.3.0/install.ps1 | iex"
    ;;
  *)
    fail "unsupported operating system '$OS_RAW'. Supported: Linux (x86_64, arm64) and macOS (arm64, x86_64). On Windows use install.ps1, on other systems build from source with: cargo install --git https://github.com/${REPO} --tag v0.3.0 --locked"
    ;;
esac

case "$ARCH_RAW_LOWER" in
  x86_64 | amd64) ARCH="x64" ;;
  arm64 | aarch64) ARCH="arm64" ;;
  *)
    fail "unsupported CPU architecture '$ARCH_RAW' on $OS. Supported: x86_64 and arm64/aarch64"
    ;;
esac

# Candidate assets in preference order.
if [ "$OS" = "linux" ]; then
  if [ "$ARCH" = "x64" ]; then
    if [ "$LIBC_PREF" = "musl" ] || [ -f /etc/alpine-release ]; then
      CANDIDATES="vibelint-Linux-X64-MUSL vibelint-Linux-X64"
    else
      CANDIDATES="vibelint-Linux-X64 vibelint-Linux-X64-MUSL"
    fi
  else
    CANDIDATES="vibelint-Linux-ARM64-MUSL"
  fi
else
  if [ "$ARCH" = "arm64" ]; then
    CANDIDATES="vibelint-macOS-ARM64"
  else
    CANDIDATES="vibelint-macOS-X64"
  fi
fi
if [ "$LIBC_PREF" = "gnu" ] && [ "$OS" = "linux" ] && [ "$ARCH" = "x64" ]; then
  CANDIDATES="vibelint-Linux-X64 vibelint-Linux-X64-MUSL"
fi

if [ -n "$BASE_OVERRIDE" ]; then
  BASE_URL="${BASE_OVERRIDE%/}"
else
  if [ -n "$VERSION" ]; then
    case "$VERSION" in
      v*) TAG="$VERSION" ;;
      *) TAG="v$VERSION" ;;
    esac
    BASE_URL="${DEFAULT_RELEASE}/download/${TAG}"
  else
    BASE_URL="${DEFAULT_RELEASE}/latest/download"
  fi
fi

# Cleanup on every exit path.
STAGE=""
cleanup() {
  if [ -n "$STAGE" ]; then rm -f "$STAGE"; fi
  if [ -n "$TMP_DIR" ] && [ -d "$TMP_DIR" ]; then
    rm -rf "$TMP_DIR"
  fi
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM HUP

TMP_ROOT="${TMPDIR:-/tmp}"
[ -n "$TMP_ROOT" ] && [ -d "$TMP_ROOT" ] || TMP_ROOT="/tmp"
TMP_DIR=$(mktemp -d "${TMP_ROOT%/}/vibelint-install.XXXXXX" 2>/dev/null) || fail "could not create a temporary directory under $TMP_ROOT"

if command -v curl >/dev/null 2>&1; then
  FETCH_KIND="curl"
elif command -v wget >/dev/null 2>&1; then
  FETCH_KIND="wget"
else
  fail "curl or wget is required to download VibeLint"
fi

fetch() {
  # fetch URL DEST
  if [ "$FETCH_KIND" = "curl" ]; then
    curl -fsSL --retry 2 --connect-timeout 20 -o "$2" "$1"
  else
    wget -q -O "$2" "$1"
  fi
}

say "Downloading SHA256SUMS from ${BASE_URL}/SHA256SUMS"
SUMS_FILE="${TMP_DIR}/SHA256SUMS"
fetch "${BASE_URL}/SHA256SUMS" "$SUMS_FILE" || fail "could not download SHA256SUMS from ${BASE_URL}. The release may not exist, or the network is unavailable. Pass --version with a published release tag."

ASSET=""
for candidate in $CANDIDATES; do
  if grep -Eq "[[:space:]]\*?${candidate}\$" "$SUMS_FILE"; then
    ASSET="$candidate"
    break
  fi
done
if [ -z "$ASSET" ]; then
  fail "no official binary for $OS/$ARCH is listed in SHA256SUMS for this release (looked for: $CANDIDATES). Check https://github.com/${REPO}/releases or build from source: cargo install --git https://github.com/${REPO} --tag v0.3.0 --locked"
fi

EXPECTED=$(grep -E "[[:space:]]\*?${ASSET}\$" "$SUMS_FILE" | head -n 1 | awk '{print $1}' | tr '[:upper:]' '[:lower:]')
case "$EXPECTED" in
  *[!0-9a-f]* | "")
    fail "the checksum entry for $ASSET in SHA256SUMS is malformed"
    ;;
esac
if [ "${#EXPECTED}" -ne 64 ]; then
  fail "the checksum entry for $ASSET in SHA256SUMS is not a SHA-256 digest"
fi

DOWNLOAD="${TMP_DIR}/${ASSET}"
say "Downloading ${ASSET}"
fetch "${BASE_URL}/${ASSET}" "$DOWNLOAD" || fail "could not download ${ASSET} from ${BASE_URL}"

if command -v sha256sum >/dev/null 2>&1; then
  ACTUAL=$(sha256sum "$DOWNLOAD" | awk '{print $1}' | tr '[:upper:]' '[:lower:]')
elif command -v shasum >/dev/null 2>&1; then
  ACTUAL=$(shasum -a 256 "$DOWNLOAD" | awk '{print $1}' | tr '[:upper:]' '[:lower:]')
else
  fail "no SHA-256 tool found (need sha256sum or shasum); refusing to install an unverified binary"
fi
if [ "$ACTUAL" != "$EXPECTED" ]; then
  fail "checksum mismatch for ${ASSET}: expected ${EXPECTED}, got ${ACTUAL}. The download was not installed."
fi
say "Checksum verified (${EXPECTED})"

mkdir -p "$INSTALL_DIR" 2>/dev/null || fail "could not create installation directory '$INSTALL_DIR'"
[ -w "$INSTALL_DIR" ] || fail "installation directory '$INSTALL_DIR' is not writable. Choose another directory with --dir DIR (no sudo is required there)."

TARGET="${INSTALL_DIR%/}/vibelint"
[ ! -d "$TARGET" ] || fail "installation target '$TARGET' is a directory"
STAGE=$(mktemp "${INSTALL_DIR%/}/.vibelint.new.XXXXXX") || fail "cannot stage the new executable"
if ! cp "$DOWNLOAD" "$STAGE"; then
  rm -f "$STAGE"
  fail "could not copy the new binary into '$INSTALL_DIR'. Any existing installation was left unchanged."
fi
chmod 755 "$STAGE" || fail "could not make the staged binary executable"
# Verify the copy on the destination filesystem, including when /tmp is noexec.
if ! NEW_VERSION=$("$STAGE" --version 2>/dev/null) || [ -z "$NEW_VERSION" ]; then
  fail "the downloaded binary could not run on this system (incompatible platform or libc). Nothing was changed."
fi
if ! mv -f "$STAGE" "$TARGET" 2>/dev/null; then
  rm -f "$STAGE"
  fail "could not replace '$TARGET'. Any existing installation was kept unchanged."
fi

STAGE=""
say "Installed ${NEW_VERSION} to ${TARGET}"

case ":${PATH}:" in
  *":${INSTALL_DIR%/}:"*) ;;
  *)
    say ""
    say "${INSTALL_DIR%/} is not on your PATH. Add it to your shell configuration:"
    say "  bash/zsh:  echo 'export PATH=\"${INSTALL_DIR%/}:\$PATH\"' >> ~/.profile  (or ~/.bashrc / ~/.zshrc)"
    say "  fish:      fish_add_path \"${INSTALL_DIR%/}\""
    say "Then open a new terminal and run: vibelint --version"
    ;;
esac
say "To upgrade later, run this installer again. To uninstall, delete: ${TARGET}"
