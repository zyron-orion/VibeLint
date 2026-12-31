# Installation

VibeLint ships as a single executable per platform. This document covers the installers, the release assets, platform support status, checksum verification and uninstall steps.

> [Download v0.5.0](https://github.com/zyron-orion/VibeLint/releases/tag/v0.5.0) and compare the SHA-256 digest with `SHA256SUMS`. For the desktop app, choose the Windows x64, Linux x64 or macOS Universal archive. See [desktop setup](desktop.md).

## One-line install

### Linux and macOS

```sh
curl -fsSL https://raw.githubusercontent.com/zyron-orion/VibeLint/v0.5.0/install.sh | sh
```

### Windows (PowerShell 5.1 or PowerShell 7)

```powershell
irm https://raw.githubusercontent.com/zyron-orion/VibeLint/v0.5.0/install.ps1 | iex
```

Prefer not to pipe a remote script into a shell? Download and inspect it first:

```sh
curl -fsSLO https://raw.githubusercontent.com/zyron-orion/VibeLint/v0.5.0/install.sh
less install.sh
sh install.sh --version v0.5.0
```

```powershell
Invoke-WebRequest https://raw.githubusercontent.com/zyron-orion/VibeLint/v0.5.0/install.ps1 -OutFile install.ps1
notepad install.ps1
powershell -ExecutionPolicy Bypass -File .\install.ps1 -Version v0.5.0
```

## Installer options

### `install.sh` (Linux, macOS)

| Option / variable | Meaning |
| --- | --- |
| `--version TAG` or `VIBELINT_VERSION` | Release tag, for example `v0.5.0` or `0.3.0`. Default: latest published release. |
| `--dir DIR` or `VIBELINT_INSTALL_DIR` | Installation directory. Default: `$HOME/.local/bin`. |
| `--help` | Usage, inspect-first alternative and uninstall command. |
| `VIBELINT_LIBC=gnu\|musl` | Preference on Linux x86_64. Default prefers the glibc build `vibelint-Linux-X64` and falls back to `vibelint-Linux-X64-MUSL` when only the musl build is listed. Alpine Linux prefers musl automatically. |
| `VIBELINT_RELEASE_BASE_URL` | Use a mirror (or a local `file://` directory) that directly contains the assets and `SHA256SUMS`. Intended for mirrors and the installer tests. |
| `VIBELINT_OS`, `VIBELINT_ARCH` | Override platform detection (testing mirrors). |

The script detects the OS and CPU architecture, downloads `SHA256SUMS` and the matching asset, verifies SHA-256 before running anything, runs `<binary> --version` as a smoke test, then installs atomically (copy to a staging file in the destination directory, `chmod 755`, rename over the target). It uses `mktemp -d` for temporary files and removes them on exit or interrupt. It never uses `sudo`, never edits shell startup files, prints the PATH line when the directory is not on `PATH`, preserves any existing installation if verification or the smoke test fails, and supports reinstall and upgrade by running it again.

Uninstall: `rm "${VIBELINT_INSTALL_DIR:-$HOME/.local/bin}/vibelint"`.

### `install.ps1` (Windows)

| Parameter / variable | Meaning |
| --- | --- |
| `-Version TAG` or `VIBELINT_VERSION` | Release tag. Default: latest published release. |
| `-InstallDir DIR` or `VIBELINT_INSTALL_DIR` | Installation directory. Default: `%LOCALAPPDATA%\Programs\VibeLint`. |
| `-AddToPath` | Opt-in: append the install directory to your **user** PATH. Without it the script only prints the exact command to run; it never modifies PATH or shell profiles by default. |
| `-Help` | Usage, inspect-first alternative and uninstall command. |
| `VIBELINT_RELEASE_BASE_URL`, `VIBELINT_OS`, `VIBELINT_ARCH` | Mirror and test overrides. |

The Windows installer supports Windows PowerShell 5.1 and PowerShell 7. It downloads `SHA256SUMS` and the matching `.exe` (x64, or ARM64 where published; ARM64 is experimental), verifies SHA-256, stages the binary next to the target, smoke-tests `--version`, then moves it into place. A failed upgrade leaves the previous `vibelint.exe` untouched. No administrator rights are required.

Uninstall: `Remove-Item -LiteralPath "$env:LOCALAPPDATA\Programs\VibeLint\vibelint.exe"`.

## Release assets

| Asset | Platform | Rust target | Status |
| --- | --- | --- | --- |
| `vibelint-Linux-X64` | Linux x86_64 (glibc) | `x86_64-unknown-linux-gnu` | **Existing target.** CI verify job tests and builds it natively on `ubuntu-latest`. Not built or executed in this Windows environment. |
| `vibelint-Windows-X64.exe` | Windows x86_64 | `x86_64-pc-windows-gnu` locally, `x86_64-pc-windows-msvc` on CI | **Existing target. Built and tested locally for 0.5.0:** compiled and executed with Rust 1.100.1 GNU toolchain in this environment. The `windows-latest` CI leg was run for earlier releases only; 0.5.0 CI has not run yet. |
| `vibelint-macOS-ARM64` | macOS Apple Silicon | `aarch64-apple-darwin` | Existing release target; CI verify job runs on `macos-latest`. Not built or executed locally in this environment. |
| `vibelint-macOS-X64` | macOS Intel | `x86_64-apple-darwin` | **New.** Cross-compiled on `macos-latest` in CI; built, not executed here. |
| `vibelint-Linux-X64-MUSL` | Linux x86_64 (static musl) | `x86_64-unknown-linux-musl` | **New.** Built with `cross` in CI; CI runs a native smoke test on the Ubuntu runner. Not built here. |
| `vibelint-Linux-ARM64-MUSL` | Linux ARM64 (static musl) | `aarch64-unknown-linux-musl` | **New, experimental.** Built with `cross` in CI; not executed on ARM64 here. |
| `vibelint-Windows-ARM64.exe` | Windows ARM64 | `aarch64-pc-windows-msvc` | **New, experimental.** CI job is `continue-on-error`; the asset is optional in the release script. Not built or tested here. |

Status meanings:

- **Built and tested:** compiled in this environment and executed (unit/integration tests or CLI smoke checks) here.
- **Built:** compiled in the configured environment, not executed.
- **Experimentally supported:** CI attempts a build; failures do not block CI and the release script attaches the asset only if it exists.
- **Unsupported:** other operating systems/architectures (FreeBSD, 32-bit x86, Windows on ARM32, RISC-V, etc.). Build from source with Cargo if it compiles; no official binary is provided.

Dependency compatibility for the new targets was inspected at the source level: the Rust crates added in v0.3.0 (`resvg`, `usvg`, `tiny-skia`, `png`, `harfrust`) are pure Rust; native C code comes only from the existing Tree-sitter grammars and the archive codecs added in v0.4.0 (`bzip2`, `xz2`, `zstd`, handled through `cc`). `gix` and Oxc remain pure Rust with `gix` SHA-1. Version 0.5.0 adds no new dependencies. The new targets have **not** been compiled in this environment; their CI job is configured but unexecuted here.

The CI `targets` job uploads `vibelint-target-<name>` artifacts. The `release-assets.yml` workflow downloads them, verifies each checksum file, builds the final `SHA256SUMS` and uploads the binaries to an existing draft release. Required new artifacts: `Linux-X64-MUSL`, `Linux-ARM64-MUSL`, `macOS-X64`. Optional/experimental: `Windows-ARM64`.

## Build from source (Cargo)

Requirements:

- Stable Rust 1.97 or newer (local verification used Rust 1.100.1).
- A C compiler for the bundled Tree-sitter grammars and SHA-1 code in `gix`. On Windows GNU toolchain: `gcc` (MinGW). On Windows MSVC, macOS and Linux: the usual platform toolchain.
- Git is only needed for `vibelint diff`.

From a checkout of the `v0.5.0` tag:

```sh
cargo install --git https://github.com/zyron-orion/VibeLint --tag v0.5.0 --locked
# or from a local checkout:
cargo install --path . --locked
# or build in place:
cargo build --release --locked
./target/release/vibelint --version
```

On Windows PowerShell, the binary is `target\release\vibelint.exe`.

## Verify a manual download

Every release includes `SHA256SUMS`. Before running a downloaded binary:

```sh
curl -fLO https://github.com/zyron-orion/VibeLint/releases/download/v0.5.0/SHA256SUMS
curl -fLO https://github.com/zyron-orion/VibeLint/releases/download/v0.5.0/vibelint-Linux-X64
sha256sum -c --ignore-missing SHA256SUMS
chmod +x vibelint-Linux-X64
./vibelint-Linux-X64 --version
```

On macOS use `shasum -a 256 -c --ignore-missing SHA256SUMS`, on Windows `Get-FileHash <file> -Algorithm SHA256`.

## Verify the installers

`tests/installers.rs` exercises both installers against a local fake release mirror (`file://` URLs, no network):

- platform selection for Linux x86_64, Linux arm64, macOS arm64 and macOS x64, and the musl preference;
- valid checksum and wrong checksum;
- missing asset and missing checksum entry;
- unreachable release base (network failure equivalent);
- unsupported OS and architecture, and Windows redirection on MSYS/MinGW;
- paths containing spaces;
- reinstall/upgrade and preservation of the existing binary after a failed upgrade;
- temporary directory cleanup;
- `--help` output including the inspect-first alternative;
- `install.ps1` install into a path with spaces, checksum failure, missing assets, unsupported architecture, non-Windows OS and help.

Run `cargo test --locked --test installers`. The shell tests use Bash (Git Bash on Windows). The three PowerShell tests execute a native Windows binary and run on Windows CI with pwsh or Windows PowerShell.

## PATH troubleshooting

The installers do not edit your shell configuration. If `vibelint` is not found after installation:

```sh
echo 'export PATH="$HOME/.local/bin:$PATH"' >> ~/.profile   # bash/zsh; or ~/.bashrc / ~/.zshrc
# fish:
fish_add_path "$HOME/.local/bin"
```

On Windows, reopen the terminal after adding the directory to PATH. Check `vibelint --version` prints `vibelint 0.5.0`.
